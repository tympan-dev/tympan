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

    fn name_of(&self, path: &str) -> String {
        self.0.join(path).to_string_lossy().into_owned()
    }
}

/// The files beside a figure. Its data lies no further than `root` through any link; a kit it
/// names, no further than its repository.
pub struct DirData {
    directory: PathBuf,
    root: Option<PathBuf>,
    /// The directory as reports name it: none for a figure that Markdown names.
    shown: PathBuf,
}

impl DirData {
    /// The directory of the figure at `figure`.
    pub fn of(figure: &Path) -> DirData {
        let parent = figure.parent().filter(|p| !p.as_os_str().is_empty());
        DirData {
            directory: parent.unwrap_or(Path::new(".")).to_owned(),
            root: None,
            shown: parent.map(Path::to_owned).unwrap_or_default(),
        }
    }

    /// The resolved `directory` of a figure that a Markdown file names: nothing outside `root`
    /// is read.
    pub fn within(directory: PathBuf, root: &Path) -> DirData {
        DirData {
            directory,
            root: Some(root.to_owned()),
            shown: PathBuf::new(),
        }
    }

    /// The directory no kit of this figure may lie outside, links followed: the nearest at or
    /// above the figure's that holds `.git`, else the figure's own.
    fn kits_within(&self) -> Option<PathBuf> {
        let directory = fs::canonicalize(&self.directory).ok()?;
        let repository = directory.ancestors().find(|d| d.join(".git").exists());
        Some(repository.unwrap_or(&directory).to_owned())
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

    fn identity(&self, path: &str) -> Option<String> {
        let found = fs::metadata(self.directory.join(path)).ok()?;
        Some(format!("{}:{}", found.dev(), found.ino()))
    }

    fn kit(&self, kit: &str) -> Result<(), String> {
        let real = fs::canonicalize(self.directory.join(kit))
            .ok()
            .filter(|p| p.is_dir())
            .ok_or("there is no such directory beside the figure.")?;
        if !self
            .kits_within()
            .is_some_and(|root| real.starts_with(root))
        {
            return Err(
                "it leads outside the figure's repository (the nearest directory with .git, \
                 else the figure's own), so it is not followed."
                    .to_owned(),
            );
        }
        if !real.join("kit.toml").is_file() {
            return Err("that directory has no kit.toml.".to_owned());
        }
        Ok(())
    }

    fn kit_file(&self, kit: &str, path: &str) -> Option<Vec<u8>> {
        let path = fs::canonicalize(self.directory.join(kit).join(path)).ok()?;
        let inside = self
            .kits_within()
            .is_some_and(|root| path.starts_with(root));
        (inside && path.is_file())
            .then(|| read(&path).ok())
            .flatten()
    }

    fn kit_file_name(&self, kit: &str, path: &str) -> String {
        let name = self.shown.join(kit).join(path);
        name.to_string_lossy().into_owned()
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

/// Writes several files as one: each beside its place first, and none is moved into place
/// until all are written. On failure, the path that failed and why.
pub fn write_together(files: &[(PathBuf, &[u8])]) -> Result<(), (PathBuf, io::Error)> {
    let mut written = Vec::with_capacity(files.len());
    let mut failed = None;
    for (dest, bytes) in files {
        let directory = dest
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let done = create_beside(directory).and_then(|(temporary, mut file)| {
            written.push(temporary);
            file.write_all(bytes).and_then(|()| file.sync_all())
        });
        // A directory in the way would stop the moving half way.
        let done = done.and_then(|()| match fs::metadata(dest) {
            Ok(there) if there.is_dir() => Err(io::Error::from(io::ErrorKind::IsADirectory)),
            Ok(_) | Err(_) => Ok(()),
        });
        if let Err(error) = done {
            failed = Some((dest.clone(), error));
            break;
        }
    }
    if failed.is_none() {
        for (temporary, (dest, _)) in written.iter().zip(files) {
            if let Err(error) = fs::rename(temporary, dest) {
                failed = Some((dest.clone(), error));
                break;
            }
        }
    }
    let Some(failed) = failed else {
        return Ok(());
    };
    for temporary in written {
        // The write's error is the one to report; a leftover file is harmless.
        drop(fs::remove_file(temporary));
    }
    Err(failed)
}

/// The file of one frame: `f.png` gives `f.2.png`.
pub fn framed(out: &Path, frame: usize) -> PathBuf {
    let extension = out.extension().unwrap_or_default().to_string_lossy();
    out.with_extension(format!("{frame}.{extension}"))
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
