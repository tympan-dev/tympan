//! The files of a run.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use tympan_engine::{DataFiles, KitFiles};

/// More than a figure or a kit file may be, so that what is too large is still told apart, and
/// an endless input ends.
const MOST: u64 = 32 << 20;

fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(MOST).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The bytes of the figure. A pipe is read like a file.
pub fn read_source(path: &Path) -> io::Result<Vec<u8>> {
    read(path)
}

/// The bytes of the earlier version: a file, or standard input for `-`.
pub fn read_earlier(path: &Path) -> io::Result<Vec<u8>> {
    if path != Path::new("-") {
        return read(path);
    }
    let mut bytes = Vec::new();
    io::stdin().lock().take(MOST).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// A kit in a directory.
pub struct DirKit(pub PathBuf);

impl KitFiles for DirKit {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let path = self.0.join(path);
        // A kit is a directory of plain files; a device or a pipe in it would never end.
        path.is_file().then(|| read(&path).ok()).flatten()
    }
}

/// The data files beside a figure, and no further than `root` through any link.
pub struct DirData {
    directory: PathBuf,
    root: Option<PathBuf>,
}

impl DirData {
    /// The directory of the figure at `figure`.
    pub fn of(figure: &Path) -> DirData {
        let parent = figure.parent().filter(|p| !p.as_os_str().is_empty());
        DirData {
            directory: parent.unwrap_or(Path::new(".")).to_owned(),
            root: None,
        }
    }

    /// The resolved `directory` of a figure that a Markdown file names: nothing outside `root`
    /// is read.
    pub fn within(directory: PathBuf, root: &Path) -> DirData {
        DirData {
            directory,
            root: Some(root.to_owned()),
        }
    }
}

impl DataFiles for DirData {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let mut path = self.directory.join(path);
        if let Some(root) = &self.root {
            path = fs::canonicalize(&path).ok()?;
            if !path.starts_with(root) {
                return None;
            }
        }
        path.is_file().then(|| read(&path).ok()).flatten()
    }
}

/// Whether two paths lead to one file, through links or another spelling.
pub fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::metadata(a), fs::metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        (Ok(_) | Err(_), Err(_)) | (Err(_), Ok(_)) => false,
    }
}

/// Writes `bytes` to a new file beside `dest` and renames it into place, so that `dest` is
/// either what it was or the whole of `bytes`.
pub fn write_atomic(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    let directory = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let (temporary, mut file) = create_beside(directory)?;
    let written = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&temporary, dest));
    if written.is_err() {
        // The write's error is the one to report; a leftover file is harmless.
        drop(fs::remove_file(&temporary));
    }
    written
}

/// A file in `directory` that did not exist: never one that is there, nor the target of a link.
fn create_beside(directory: &Path) -> io::Result<(PathBuf, File)> {
    let mut attempt = 0_u32;
    loop {
        let path = directory.join(format!(".tympan-{}-{attempt}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && attempt < 100 => {
                attempt = attempt.saturating_add(1);
            }
            Err(error) => return Err(error),
        }
    }
}
