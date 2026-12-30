//! The files of a run.
//!
//! Directory reads are confined with [`tauten::cap::ReadDir`] and atomic writes publish through
//! [`tauten::durable::publish_atomic`] backed by [`tauten::cap::WriteDir`] (write temp -> fsync
//! temp -> rename -> fsync dir) so partial writes never leave stale or truncated figures.
//!
//! What a capability cannot do yet (a bounded read, a file's identity, resolving links, the
//! steps of a publish) goes through the small functions at the top, one call to the system each.
//! `tauten-startup-ratchet.toml` counts them, and the count may only shrink: call these, do not
//! reach for `std::fs` again.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

use tauten::cap::{CapError, ReadDir, WriteDir};
use tauten::durable::{PublishStorage, StorageError, publish_atomic};
use tympan_engine::{DataFiles, KitFiles};

/// More than a figure or a kit file may be, so that what is too large is still told apart, and
/// an endless input ends.
const MOST: u64 = 32 << 20;

fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(MOST).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The path with every link followed.
pub fn real(path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path)
}

/// The device and inode of what is at `path`, links followed.
fn identity_of(path: &Path) -> Option<(u64, u64)> {
    let found = fs::metadata(path).ok()?;
    Some((found.dev(), found.ino()))
}

fn is_directory(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|found| found.is_dir())
}

/// Flushes a file or a directory to the disk.
fn sync(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

/// Moves a finished file into place, never onto a directory.
fn move_into_place(from: &Path, to: &Path) -> io::Result<()> {
    if is_directory(to) {
        return Err(io::Error::from(io::ErrorKind::IsADirectory));
    }
    fs::rename(from, to)
}

/// Writes a file that did not exist: never one that is there, nor the target of a link.
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    File::create_new(path)?.write_all(bytes)
}

/// Removes a temporary file after a failed write. That failure is the one to report; a leftover
/// file is harmless.
fn discard(path: &Path) {
    drop(fs::remove_file(path));
}

/// The error of a capability as one of the system, its message without a prefix.
fn io_error(error: CapError) -> io::Error {
    match error {
        CapError::Io { kind, message } => io::Error::new(kind, message),
        CapError::PathEscape(_)
        | CapError::PolicyDenied(_)
        | CapError::ProgramNotAllowed(_)
        | CapError::TooLarge { .. } => io::Error::other(error.to_string()),
    }
}

/// All the bytes of a plain file, however many, read through its directory's [`ReadDir`].
pub fn read_whole(path: &Path) -> io::Result<Vec<u8>> {
    let directory = path.parent().unwrap_or(Path::new("/"));
    crate::open_read_dir(directory)
        .and_then(|dir| dir.read(path.file_name().unwrap_or_default()))
        .map_err(io_error)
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

/// A kit in a directory, confined by a [`ReadDir`] capability minted at startup.
pub struct DirKit {
    shown: PathBuf,
    cap: ReadDir,
}

impl DirKit {
    /// Opens a kit directory through the startup [`ReadDir`] capability boundary.
    pub fn open(path: PathBuf) -> Option<DirKit> {
        let cap = crate::open_read_dir(&path).ok()?;
        Some(DirKit { shown: path, cap })
    }
}

impl KitFiles for DirKit {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        // Confine relative kit lookups inside the kit's `ReadDir` root (rejecting `..` and
        // symlink escapes) and read only plain files up to `MOST` bytes.
        let bytes = self.cap.read(path).ok()?;
        let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        (len <= MOST).then_some(bytes)
    }

    fn name_of(&self, path: &str) -> String {
        self.shown.join(path).to_string_lossy().into_owned()
    }
}

/// The files beside a figure. Its data lies no further than `root` through any link; a kit it
/// names, no further than its repository.
pub struct DirData {
    directory: PathBuf,
    root: Option<PathBuf>,
    root_cap: Option<ReadDir>,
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
            root_cap: None,
            shown: parent.map(Path::to_owned).unwrap_or_default(),
        }
    }

    /// The resolved `directory` of a figure that a Markdown file names: nothing outside `root`
    /// is read.
    pub fn within(directory: PathBuf, root: &Path) -> DirData {
        let root_cap = crate::open_read_dir(root).ok();
        DirData {
            directory,
            root: Some(root.to_owned()),
            root_cap,
            shown: PathBuf::new(),
        }
    }

    /// The directory no kit of this figure may lie outside, links followed: the nearest at or
    /// above the figure's that holds `.git`, else the figure's own.
    fn kits_within(&self) -> Option<PathBuf> {
        let directory = real(&self.directory).ok()?;
        let repository = directory.ancestors().find(|d| d.join(".git").exists());
        Some(repository.unwrap_or(&directory).to_owned())
    }
}

impl DataFiles for DirData {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let mut resolved = self.directory.join(path);
        if let Some(root) = &self.root {
            resolved = real(&resolved).ok()?;
            if !resolved.starts_with(root) {
                return None;
            }
            if let Some(cap) = &self.root_cap
                && let Ok(rel) = resolved.strip_prefix(cap.root())
            {
                let bytes = cap.read(rel).ok()?;
                let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
                return (len <= MOST).then_some(bytes);
            }
        }
        resolved.is_file().then(|| read(&resolved).ok()).flatten()
    }

    fn identity(&self, path: &str) -> Option<String> {
        let (device, inode) = identity_of(&self.directory.join(path))?;
        Some(format!("{device}:{inode}"))
    }

    fn kit(&self, kit: &str) -> Result<(), String> {
        let real = real(&self.directory.join(kit))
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
        let path = real(&self.directory.join(kit).join(path)).ok()?;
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
    identity_of(a).is_some_and(|a| identity_of(b) == Some(a))
}

/// Rejects any path component other than a single plain filename inside a [`WriteDir`] root.
fn plain_file_name(name: &str) -> Result<&Path, StorageError> {
    let p = Path::new(name);
    let mut comps = p.components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => Ok(p),
        _ => Err(StorageError::Io(format!(
            "refused non-local file name `{name}`"
        ))),
    }
}

/// Real filesystem [`PublishStorage`] backed by a [`WriteDir`] capability.
///
/// Implements the four crash-safe atomic publish steps (`write_temp` -> `sync_temp` -> `rename`
/// -> `sync_dir`) confined strictly within `dir.root()`.
struct DirPublishStorage {
    dir: WriteDir,
}

impl DirPublishStorage {
    fn new(dir: WriteDir) -> Self {
        Self { dir }
    }

    fn path_of(&self, name: &str) -> Result<PathBuf, StorageError> {
        let rel = plain_file_name(name)?;
        Ok(self.dir.root().join(rel))
    }
}

impl PublishStorage for DirPublishStorage {
    fn write_temp(&self, temp_name: &str, bytes: &[u8]) -> Result<(), StorageError> {
        let path = self.path_of(temp_name)?;
        write_new(&path, bytes).map_err(|e| StorageError::Io(e.to_string()))
    }

    fn sync_temp(&self, temp_name: &str) -> Result<(), StorageError> {
        let path = self.path_of(temp_name)?;
        sync(&path).map_err(|e| StorageError::Io(e.to_string()))
    }

    fn rename(&self, temp_name: &str, target_name: &str) -> Result<(), StorageError> {
        let from = self.path_of(temp_name)?;
        let to = self.path_of(target_name)?;
        move_into_place(&from, &to).map_err(|e| StorageError::Io(e.to_string()))
    }

    fn sync_dir(&self) -> Result<(), StorageError> {
        sync(self.dir.root()).map_err(|e| StorageError::Io(e.to_string()))
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, StorageError> {
        let rel = plain_file_name(name)?;
        self.dir
            .read(rel)
            .map_err(|e| StorageError::Io(e.to_string()))
    }
}

fn open_existing_write_dir(directory: &Path) -> io::Result<WriteDir> {
    if !directory.is_dir() {
        return Err(io::Error::from(io::ErrorKind::NotFound));
    }
    crate::open_write_dir(directory).map_err(|e| io::Error::other(e.to_string()))
}

fn reserve_temp_name(directory: &Path) -> io::Result<String> {
    let mut attempt = 0_u32;
    loop {
        let name = format!(".tympan-{}-{attempt}.tmp", std::process::id());
        if !directory.join(&name).exists() {
            return Ok(name);
        }
        if attempt >= 100 {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        attempt = attempt.saturating_add(1);
    }
}

/// Writes `bytes` to a new file beside `dest`, fsyncs the temporary file, atomically renames it
/// into place, and fsyncs the parent directory via [`tauten::durable::publish_atomic`].
pub fn write_atomic(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    let directory = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let target_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid output file name"))?;
    let write_dir = open_existing_write_dir(directory)?;
    let root = write_dir.root().to_path_buf();
    let temp_name = reserve_temp_name(&root)?;
    let storage = DirPublishStorage::new(write_dir);
    let published = publish_atomic(&storage, &temp_name, target_name, bytes);
    if let Err(err) = published {
        discard(&root.join(&temp_name));
        return Err(io::Error::other(err.to_string()));
    }
    Ok(())
}

/// Writes several files as one: each is written and fsynced beside its target through a
/// [`WriteDir`] capability first, none is moved into place until all are ready, and each
/// touched directory is fsynced after rename. On failure, the path that failed and why.
pub fn write_together(files: &[(PathBuf, &[u8])]) -> Result<(), (PathBuf, io::Error)> {
    let mut staged: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(files.len());
    let mut dirs_to_sync: BTreeSet<PathBuf> = BTreeSet::new();
    let mut failed = None;
    for (dest, bytes) in files {
        let directory = dest
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let done = open_existing_write_dir(directory).and_then(|write_dir| {
            let root = write_dir.root().to_path_buf();
            let temporary = write_beside(&root, bytes)?;
            staged.push((temporary.clone(), dest.clone()));
            dirs_to_sync.insert(root);
            sync(&temporary)?;
            // A directory in the way would stop the moving half way.
            if is_directory(dest) {
                return Err(io::Error::from(io::ErrorKind::IsADirectory));
            }
            Ok(())
        });
        if let Err(error) = done {
            failed = Some((dest.clone(), error));
            break;
        }
    }
    if failed.is_none() {
        for (temporary, dest) in &staged {
            if let Err(error) = move_into_place(temporary, dest) {
                failed = Some((dest.clone(), error));
                break;
            }
        }
    }
    if failed.is_none() {
        for dir in &dirs_to_sync {
            if let Err(error) = sync(dir) {
                failed = Some((dir.clone(), error));
                break;
            }
        }
    }
    let Some(failed) = failed else {
        return Ok(());
    };
    for (temporary, _) in &staged {
        discard(temporary);
    }
    Err(failed)
}

/// The file of one frame: `f.png` gives `f.2.png`.
pub fn framed(out: &Path, frame: usize) -> PathBuf {
    let extension = out.extension().unwrap_or_default().to_string_lossy();
    out.with_extension(format!("{frame}.{extension}"))
}

/// Writes `bytes` to a new temporary file in `directory` and gives its path. Of a file that could
/// not be written whole, nothing is left.
fn write_beside(directory: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let mut attempt = 0_u32;
    loop {
        let path = directory.join(format!(".tympan-{}-{attempt}.tmp", std::process::id()));
        match write_new(&path, bytes) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if attempt >= 100 {
                    return Err(error);
                }
                attempt = attempt.saturating_add(1);
            }
            Err(error) => {
                discard(&path);
                return Err(error);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauten::durable::{FailPoint, FakeFs};

    #[test]
    fn durable_publish_passes_fake_fs_conformance_and_fault_injection() {
        let fake = FakeFs::new();
        publish_atomic(&fake, "out.svg.tmp", "out.svg", b"<svg/>").unwrap();
        assert_eq!(fake.verify_publish_conformance(true), Ok(()));
        assert_eq!(fake.read("out.svg").unwrap(), b"<svg/>");

        for point in [
            FailPoint::WriteTemp,
            FailPoint::SyncTemp,
            FailPoint::Rename,
            FailPoint::SyncDir,
        ] {
            let f = FakeFs::new();
            f.fail_next(point);
            let res = publish_atomic(&f, "out.svg.tmp", "out.svg", b"<svg/>");
            assert!(res.is_err());
            assert_eq!(f.verify_publish_conformance(false), Ok(()));
        }
    }

    #[test]
    fn dir_kit_and_write_atomic_confine_to_capabilities() {
        let base = std::env::temp_dir().join(format!("tympan-cap-files-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let target = base.join("kit.toml");
        write_atomic(&target, b"kit = 1\n").unwrap();
        let kit = DirKit::open(base.clone()).unwrap();
        assert_eq!(
            kit.read("kit.toml").as_deref(),
            Some(b"kit = 1\n".as_slice())
        );
        assert_eq!(kit.read("../etc/passwd"), None);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn files_written_together_are_all_there_or_none_is() {
        let base = std::env::temp_dir().join(format!("tympan-together-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("taken")).unwrap();
        let (a, b, taken) = (base.join("a.svg"), base.join("b.svg"), base.join("taken"));
        let there = || {
            let mut names: Vec<_> = fs::read_dir(&base)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };

        // A directory in the way of the second: the first is not written either.
        let failed = write_together(&[(a.clone(), b"a"), (taken.clone(), b"b")]).unwrap_err();
        assert_eq!(failed.0, taken);
        assert_eq!(failed.1.kind(), io::ErrorKind::IsADirectory);
        assert_eq!(there(), ["taken"]);

        write_together(&[(a.clone(), b"a"), (b.clone(), b"b")]).unwrap();
        assert_eq!(there(), ["a.svg", "b.svg", "taken"]);
        assert_eq!(fs::read(&b).unwrap(), b"b");
        // One file by another spelling is the same, and a missing one is never the same.
        assert!(same_file(&a, &base.join("taken/../a.svg")));
        assert!(!same_file(&a, &b));
        assert!(!same_file(&base.join("no"), &base.join("no")));
        let _ = fs::remove_dir_all(&base);
    }
}
