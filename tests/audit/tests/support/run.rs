//! The real binary, run with a limit on time and on memory.

use std::io::Read;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::support::root;

/// The most address space of one run, in KiB.
pub const MEMORY_KIB: u64 = 2 << 20;

/// How much longer than its processor time a run may take by the clock. It is only for a run that
/// waits and does not work: on a busy machine a run's share of a processor can be this small.
const WAITING: u32 = 10;

/// The signal of a process that used up its processor time.
const SIGXCPU: i32 = 24;

/// The `tympan` binary, built once, with the checks of a debug build and optimised so that a
/// run is quick. It has a target directory of its own: the flag would rebuild the root
/// workspace's. `TYMPAN_BIN` names another binary.
pub fn binary() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(|| {
        if let Some(given) = std::env::var_os("TYMPAN_BIN") {
            return PathBuf::from(given);
        }
        let target = root().join("target/audit-bin");
        let status = Command::new(env!("CARGO"))
            .args(["build", "--locked", "-q", "-p", "tympan", "--manifest-path"])
            .arg(root().join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target)
            .env("CARGO_PROFILE_DEV_OPT_LEVEL", "2")
            .status()
            .expect("cargo");
        assert!(status.success(), "tympan did not build");
        target.join("debug/tympan")
    })
}

/// What a run did.
#[derive(Debug)]
pub struct Ran {
    /// `None`: ended by a signal.
    pub status: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub timed_out: bool,
    pub took: Duration,
}

/// Runs the binary in `dir` with these arguments. `limit` is processor time, so that what else the
/// machine does decides nothing; by the clock a run may take [`WAITING`] times as long.
pub fn tympan(dir: &Path, arguments: &[&str], limit: Duration, env: &[(&str, &str)]) -> Ran {
    let mut command = Command::new("sh");
    command
        .args([
            "-c",
            &format!(
                "ulimit -v {MEMORY_KIB}; ulimit -S -t {}; exec \"$0\" \"$@\"",
                limit.as_secs().max(1)
            ),
        ])
        .arg(binary())
        .args(arguments)
        .envs(env.iter().copied())
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let started = Instant::now();
    let mut child = command.spawn().expect("sh");
    let drain = |mut from: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = from.read_to_end(&mut bytes);
            bytes
        })
    };
    let out = drain(Box::new(child.stdout.take().unwrap()));
    let err = drain(Box::new(child.stderr.take().unwrap()));
    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait") {
            break status;
        }
        if started.elapsed() > limit * WAITING {
            timed_out = true;
            let _ = child.kill();
            break child.wait().expect("wait");
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    Ran {
        status: status.code(),
        stdout: out.join().unwrap(),
        stderr: err.join().unwrap(),
        timed_out: timed_out || status.signal() == Some(SIGXCPU),
        took: started.elapsed(),
    }
}

/// A fresh directory under the system's temporary one, removed when dropped.
#[derive(Debug)]
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("tympan-audit-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        Scratch(dir)
    }

    /// The names in it, sorted.
    pub fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .expect("the scratch directory")
            .map(|e| {
                e.expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
