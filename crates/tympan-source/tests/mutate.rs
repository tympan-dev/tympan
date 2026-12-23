//! Hostile input: thousands of damaged fixtures, the same on every run. Each gives a figure or a
//! non-empty list of diagnostics, and none panics.

use tympan_source::{MAX_DIAGNOSTICS, parse};

const SEEDS: [&[u8]; 6] = [
    include_bytes!("fixtures/valid/rfc-readings.toml"),
    include_bytes!("fixtures/valid/05-school-timetable.toml"),
    include_bytes!("fixtures/valid/06-greenhouse.toml"),
    include_bytes!("fixtures/valid/07-book-loan-states.toml"),
    include_bytes!("fixtures/valid/10-ferry-terminal.toml"),
    include_bytes!("fixtures/invalid/s017-via.toml"),
];

/// Pieces that reach further than random bytes.
const PIECES: [&[u8]; 24] = [
    b"[",
    b"]",
    b"{",
    b"}",
    b"\"",
    b"\"\"\"",
    b"'",
    b"\n",
    b".",
    b" ",
    b"=",
    b",",
    b"#",
    b"\\",
    b"[[edge]]\n",
    b"[box.a]\n",
    b"areas = ",
    b"-",
    b"1e999",
    b"0.0001",
    b"99999999999999999999",
    b"edge[0].label",
    b":",
    b"\xc3\xa9\xf0",
];

/// xorshift64.
struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound.max(1) as u64) as usize
    }
}

fn mutate(random: &mut Random, bytes: &mut Vec<u8>) {
    let at = random.below(bytes.len());
    let end = (at + random.below(40)).min(bytes.len());
    let piece = PIECES[random.below(PIECES.len())];
    match random.below(6) {
        0 => drop(bytes.drain(at..end)),
        1 => drop(bytes.splice(at..at, piece.iter().copied())),
        2 => drop(bytes.splice(at..end, piece.iter().copied())),
        3 => {
            if let Some(b) = bytes.get_mut(at) {
                *b = random.below(256) as u8;
            }
        }
        4 => {
            let copy = bytes[at..end].to_vec();
            let to = random.below(bytes.len());
            drop(bytes.splice(to..to, copy));
        }
        _ => {
            // Swap two lines: tables and keys move about.
            let mut lines: Vec<&[u8]> = bytes.split(|&b| b == b'\n').collect();
            let (a, b) = (random.below(lines.len()), random.below(lines.len()));
            lines.swap(a, b);
            *bytes = lines.join(&b'\n');
        }
    }
}

#[test]
fn damaged_fixtures_never_panic() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut accepted = 0;
    for round in 0..6000 {
        let mut bytes = SEEDS[round % SEEDS.len()].to_vec();
        for _ in 0..=random.below(8) {
            mutate(&mut random, &mut bytes);
        }
        match parse("figure.toml", &bytes) {
            Ok(_) => accepted += 1,
            Err(errors) => {
                assert!(!errors.is_empty() && errors.len() <= MAX_DIAGNOSTICS);
                for error in &errors {
                    let code = error.code().to_string();
                    assert!(code.starts_with('S'), "{code} {}", error.message);
                    let location = error.subjects.first().and_then(|s| s.location);
                    if let Some(location) = location {
                        assert!(location.span().end() <= bytes.len());
                    }
                }
            }
        }
    }
    // Some damage is harmless; if none were, the mutations would only test the TOML parser.
    assert!(accepted > 100, "only {accepted} accepted");
}
