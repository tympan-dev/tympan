//! Greedy LZ77: the input as literal runs and copies of bytes seen before.

/// Maximum LZ77 lookback distance (fits well within `WBITS = 16`, window `65520`).
const MAX_DISTANCE: usize = 32_768;

/// Minimum LZ77 match length.
const MIN_MATCH: usize = 4;

/// Maximum LZ77 match length (kept modest so copy extra bits stay tiny).
const MAX_MATCH: usize = 258;

/// Hash table size (power of two).
const HASH_BITS: usize = 13;
const HASH_SIZE: usize = 1 << HASH_BITS;

/// One LZ77 command: `insert_len` literal bytes starting at `lit_start`, optionally followed
/// by a copy of `copy_len` bytes from `distance` bytes earlier (`distance == 0` marks the
/// trailing literal-only command at end of block).
#[derive(Clone, Copy)]
pub(super) struct Command {
    pub(super) lit_start: usize,
    pub(super) insert_len: usize,
    pub(super) copy_len: usize,
    pub(super) distance: usize,
}

impl Command {
    /// The bytes of `input` that the command inserts.
    pub(super) fn literals(self, input: &[u8]) -> &[u8] {
        let end = self.lit_start.saturating_add(self.insert_len);
        input.get(self.lit_start..end).unwrap_or_default()
    }
}

/// An earlier occurrence of the bytes at a position.
#[derive(Clone, Copy)]
struct Match {
    len: usize,
    distance: usize,
}

fn hash3(a: u8, b: u8, c: u8) -> usize {
    let v = (u32::from(a) << 16) | (u32::from(b) << 8) | u32::from(c);
    let h = v.wrapping_mul(0x1e35_a7bd) >> (32 - HASH_BITS);
    usize::try_from(h).unwrap_or(0) & (HASH_SIZE - 1)
}

/// The last two positions of each three-byte hash, the newer first.
struct Matcher<'a> {
    input: &'a [u8],
    table: Vec<[usize; 2]>,
}

impl Matcher<'_> {
    /// The hash of the three bytes at `pos`, when there are three.
    fn hash_at(&self, pos: usize) -> Option<usize> {
        match self.input.get(pos..pos.saturating_add(3))? {
            &[a, b, c] => Some(hash3(a, b, c)),
            _ => None,
        }
    }

    /// Records `pos` under its hash `h`.
    fn remember(&mut self, h: usize, pos: usize) {
        if let Some(bucket) = self.table.get_mut(h) {
            bucket[1] = bucket[0];
            bucket[0] = pos;
        }
    }

    /// The longest match for `pos` among the positions remembered under `h`, the newer one
    /// on a tie.
    fn longest(&self, h: usize, pos: usize) -> Option<Match> {
        let mut best: Option<Match> = None;
        for &cand in self.table.get(h)? {
            if cand == usize::MAX || cand >= pos {
                continue;
            }
            let distance = pos.saturating_sub(cand);
            if distance == 0 || distance > MAX_DISTANCE {
                continue;
            }
            let len = self.common_len(cand, pos);
            if len >= MIN_MATCH && best.is_none_or(|b| len > b.len) {
                best = Some(Match { len, distance });
            }
        }
        best
    }

    /// How many bytes from `cand` and from `pos` agree, up to the longest match.
    fn common_len(&self, cand: usize, pos: usize) -> usize {
        let input = self.input;
        let max_len = input.len().saturating_sub(pos).min(MAX_MATCH);
        let mut len = 0_usize;
        while len < max_len
            && input.get(cand.saturating_add(len)) == input.get(pos.saturating_add(len))
        {
            len = len.saturating_add(1);
        }
        len
    }

    /// Records the positions inside a match, for better match coverage.
    fn remember_within(&mut self, start: usize, end: usize) {
        let mut p = start.saturating_add(1);
        while p < end
            && let Some(h) = self.hash_at(p)
        {
            self.remember(h, p);
            p = p.saturating_add(1);
        }
    }
}

/// Greedy LZ77 tokenizer with 2-way deterministic hash table.
pub(super) fn tokenize(input: &[u8]) -> Vec<Command> {
    let mut matcher = Matcher {
        input,
        table: vec![[usize::MAX; 2]; HASH_SIZE],
    };
    let mut commands = Vec::new();
    let mut lit_start = 0_usize;
    let mut pos = 0_usize;

    while pos.saturating_add(MIN_MATCH) <= input.len() {
        let Some(h) = matcher.hash_at(pos) else {
            break;
        };
        let best = matcher.longest(h, pos);
        matcher.remember(h, pos);
        let Some(found) = best else {
            pos = pos.saturating_add(1);
            continue;
        };
        commands.push(Command {
            lit_start,
            insert_len: pos.saturating_sub(lit_start),
            copy_len: found.len,
            distance: found.distance,
        });
        let end = pos.saturating_add(found.len);
        matcher.remember_within(pos, end);
        pos = end;
        lit_start = end;
    }

    if lit_start < input.len() {
        commands.push(Command {
            lit_start,
            insert_len: input.len().saturating_sub(lit_start),
            copy_len: 2,
            distance: 0,
        });
    }
    commands
}
