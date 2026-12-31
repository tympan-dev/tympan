//! The files of a run.
//!
//! Everything goes through the capabilities of [`tauten::cap`], which `main` hands out: what is
//! read, through a [`ReadDir`]; what is written, staged and synced beside its target by a
//! [`WriteDir`] and then moved into place, so that no figure is ever left half written. Nothing
//! here calls the system by itself, and `scripts/tauten-check` refuses it.

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use tauten::cap::{CapError, FileId, FileInfo, ReadDir, StagedWrite};
use tympan_engine::{DataFiles, KitFiles};

/// More than a figure or a kit file may be, so that what is too large is still told apart, and
/// an endless input ends.
const MOST: u64 = 32 << 20;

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

/// The directory a file lies in, `.` for a bare name.
fn parent_of(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// A path that a person or a figure named, wherever it leads. What may not be left (a kit, the
/// repository of a figure) is checked on the [`Place::real`] path, by who knows the bounds.
pub struct Place {
    disk: ReadDir,
    /// From the root of the disk, links followed in all but the last component.
    path: PathBuf,
}

impl Place {
    /// The place of `path`, whose directory has to be there.
    pub fn of(path: &Path) -> io::Result<Place> {
        let whole = match path.file_name() {
            Some(name) => crate::open_read_dir(parent_of(path)).map(|dir| dir.root().join(name)),
            // `..`, `.` and `/` name a directory, which has no name of its own here.
            None => crate::open_read_dir(path).map(|dir| dir.root().to_owned()),
        };
        let whole = whole.map_err(io_error)?;
        let root = Path::new("/");
        Ok(Place {
            disk: crate::open_read_dir(root).map_err(io_error)?,
            path: whole.strip_prefix(root).unwrap_or(&whole).to_owned(),
        })
    }

    /// What is there, links followed.
    pub fn info(&self) -> io::Result<FileInfo> {
        self.disk.metadata(&self.path).map_err(io_error)
    }

    /// What is there, a link as itself.
    pub fn itself(&self) -> io::Result<FileInfo> {
        self.disk.symlink_metadata(&self.path).map_err(io_error)
    }

    /// The path with every link followed, of something that is there.
    pub fn real(&self) -> io::Result<PathBuf> {
        self.info()?;
        self.disk.resolve(&self.path).map_err(io_error)
    }

    /// All its bytes; an error when they are more than [`MOST`].
    pub fn read(&self) -> io::Result<Vec<u8>> {
        self.disk.read_bounded(&self.path, MOST).map_err(io_error)
    }
}

/// The path with every link followed.
pub fn real(path: &Path) -> io::Result<PathBuf> {
    Place::of(path)?.real()
}

/// Whether anything is at `path`, links followed.
pub fn is_there(path: &Path) -> bool {
    Place::of(path).is_ok_and(|place| place.info().is_ok())
}

fn is_directory(path: &Path) -> bool {
    Place::of(path).is_ok_and(|place| place.info().is_ok_and(|found| found.is_dir))
}

/// The bytes of the plain file at `path`, or `None`.
fn read_plain(path: &Path) -> Option<Vec<u8>> {
    let place = Place::of(path).ok()?;
    place.info().ok()?.is_file.then(|| place.read().ok())?
}

/// Which file is at `path`, links followed.
fn identity_of(path: &Path) -> Option<FileId> {
    Place::of(path).ok()?.info().ok()?.id
}

/// The start of a file named on the command line, which may be a pipe.
fn read_named(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    crate::open_named(path)?
        .take(MOST)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The bytes of the figure. A pipe is read like a file.
pub fn read_source(path: &Path) -> io::Result<Vec<u8>> {
    read_named(path)
}

/// The bytes of the earlier version: a file, or standard input for `-`.
pub fn read_earlier(path: &Path) -> io::Result<Vec<u8>> {
    if path != Path::new("-") {
        return read_named(path);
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
        let directory = real(&self.directory).ok()?;
        let repository = directory.ancestors().find(|d| is_there(&d.join(".git")));
        Some(repository.unwrap_or(&directory).to_owned())
    }
}

impl DataFiles for DirData {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let mut path = self.directory.join(path);
        if let Some(root) = &self.root {
            path = real(&path).ok()?;
            if !path.starts_with(root) {
                return None;
            }
        }
        read_plain(&path)
    }

    fn identity(&self, path: &str) -> Option<String> {
        let id = identity_of(&self.directory.join(path))?;
        Some(format!("{id:?}"))
    }

    fn kit(&self, kit: &str) -> Result<(), String> {
        let real = real(&self.directory.join(kit))
            .ok()
            .filter(|p| is_directory(p))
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
        if read_plain(&real.join("kit.toml")).is_none() {
            return Err("that directory has no kit.toml.".to_owned());
        }
        Ok(())
    }

    fn kit_file(&self, kit: &str, path: &str) -> Option<Vec<u8>> {
        let path = real(&self.directory.join(kit).join(path)).ok()?;
        let inside = self
            .kits_within()
            .is_some_and(|root| path.starts_with(root));
        if inside { read_plain(&path) } else { None }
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

/// `bytes` beside `dest`, whole and on the disk, but not yet in its place. Dropped, it is gone.
fn staged(dest: &Path, bytes: &[u8]) -> io::Result<StagedWrite> {
    let name = dest
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid output file name"))?;
    crate::open_write_dir(parent_of(dest))
        .and_then(|dir| dir.stage(name, bytes))
        .map_err(io_error)
}

/// Writes `bytes` to `dest`, which is as it was until they are all on the disk, and stays as open
/// to others as it was.
pub fn write_atomic(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    staged(dest, bytes)?.commit().map_err(io_error)
}

/// Writes several files as one: none is moved into its place until all are on the disk beside
/// theirs. On failure, the path that failed and why.
pub fn write_together(files: &[(PathBuf, &[u8])]) -> Result<(), (PathBuf, io::Error)> {
    let mut ready = Vec::with_capacity(files.len());
    for (dest, bytes) in files {
        ready.push(staged(dest, bytes).map_err(|error| (dest.clone(), error))?);
    }
    for ((dest, _), file) in files.iter().zip(ready) {
        file.commit()
            .map_err(|error| (dest.clone(), io_error(error)))?;
    }
    Ok(())
}

/// The file of one frame: `f.png` gives `f.2.png`.
pub fn framed(out: &Path, frame: usize) -> PathBuf {
    let extension = out.extension().unwrap_or_default().to_string_lossy();
    out.with_extension(format!("{frame}.{extension}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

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
    fn a_file_written_over_stays_as_open_to_others_as_it_was() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("tympan-modes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        for open_to in [0o600, 0o640, 0o755] {
            let (one, two) = (base.join("one.md"), base.join("two.svg"));
            for path in [&one, &two] {
                fs::write(path, "old").unwrap();
                fs::set_permissions(path, fs::Permissions::from_mode(open_to)).unwrap();
            }
            write_atomic(&one, b"new").unwrap();
            write_together(&[(two.clone(), b"new")]).unwrap();
            for path in [&one, &two] {
                assert_eq!(fs::read(path).unwrap(), b"new");
                assert_eq!(mode(path), open_to);
            }
        }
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

    /// What a run writes takes the place of a link; what the link leads to is not touched, and is
    /// never outside the directory by surprise.
    #[test]
    fn a_link_in_the_way_is_replaced_and_not_followed() {
        let base = std::env::temp_dir().join(format!("tympan-links-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("out/sub")).unwrap();
        fs::write(base.join("theirs"), b"theirs").unwrap();
        fs::write(base.join("out/sub/ours"), b"ours").unwrap();
        for (name, to) in [
            ("escaping", "../theirs"),
            ("within", "sub/ours"),
            ("dangling", "nowhere"),
        ] {
            let link = base.join("out").join(name);
            symlink(to, &link).unwrap();
            assert!(
                Place::of(&link).unwrap().itself().unwrap().is_symlink,
                "{name}"
            );
            write_atomic(&link, b"new").unwrap();
            assert!(!link.is_symlink(), "{name}");
            assert_eq!(fs::read(&link).unwrap(), b"new");
        }
        assert_eq!(fs::read(base.join("theirs")).unwrap(), b"theirs");
        assert_eq!(fs::read(base.join("out/sub/ours")).unwrap(), b"ours");
        assert!(!base.join("out/nowhere").exists());
        let _ = fs::remove_dir_all(&base);
    }
}
