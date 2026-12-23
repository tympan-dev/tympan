//! What the audits share: the corpus, a random source, running the real binary, reading an SVG
//! back, finding overlaps in it and writing random figures.
//!
//! Nothing here asks the checker what it thinks: [`overlap`] works from the numbers in the SVG
//! and from what the source says belongs together.

pub mod generate;
pub mod overlap;
pub mod run;
pub mod svg;

use std::path::{Path, PathBuf};

/// The repository's root.
#[must_use]
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A number from the environment, for longer runs by hand.
#[must_use]
pub fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Every figure in the gallery and the examples, by path relative to the root. A name that ends
/// `-refused.toml` is an example of a figure that must not pass.
#[must_use]
pub fn corpus() -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let dirs = [
        "gallery/tympan",
        "examples",
        "examples/overrides",
        "examples/vocabulary",
        "examples/math",
    ];
    for dir in dirs {
        let entries = std::fs::read_dir(root().join(dir)).expect("a corpus directory");
        for entry in entries {
            let path = entry.expect("a directory entry").path();
            if path.extension().is_some_and(|e| e == "toml") {
                let name = format!("{dir}/{}", path.file_name().unwrap().to_string_lossy());
                found.push((name, std::fs::read(&path).expect("a figure")));
            }
        }
    }
    found.sort();
    assert!(found.len() >= 40, "the corpus has shrunk: {}", found.len());
    found
}

/// SplitMix64: small, seeded and the same everywhere.
#[derive(Clone, Debug)]
pub struct Rng(pub u64);

impl Rng {
    pub fn word(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number below `n`, which is not zero.
    pub fn below(&mut self, n: usize) -> usize {
        (self.word() % n as u64) as usize
    }

    /// True `percent` times in a hundred.
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    pub fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }
}

/// Runs `work` on every index below `count`, on a few threads, and returns the results in order.
pub fn parallel<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::with_capacity(count));
    let threads = setting("AUDIT_JOBS", 4).max(1);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= count {
                        break;
                    }
                    let result = work(i);
                    done.lock().unwrap().push((i, result));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

/// The figures of [`corpus`] that pass.
#[must_use]
pub fn passing() -> Vec<(String, Vec<u8>)> {
    let mut all = corpus();
    all.retain(|(name, _)| !name.ends_with("-refused.toml"));
    all
}
