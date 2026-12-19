//! What the loader asks of a file system, the real one, and one that remembers
//! what it read from one check of a program to the next.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// What tells a file from what it was: when it was last written, its length, and
/// which file it is to the system (where the system says: the number of the file,
/// and when anything of it last changed, its times among that). A file put in the
/// place of another with the length and the time of the other is another file.
pub type Stamp = (SystemTime, u64, [i128; 3]);

/// Which file this is to the system, and when anything of it last changed.
#[cfg(unix)]
fn identity(known: &fs::Metadata) -> [i128; 3] {
    use std::os::unix::fs::MetadataExt;
    [
        i128::from(known.ino()),
        i128::from(known.ctime()),
        i128::from(known.ctime_nsec()),
    ]
}

/// Nothing, where the system does not say.
#[cfg(not(unix))]
fn identity(_: &fs::Metadata) -> [i128; 3] {
    [0; 3]
}

/// The file system as the module graph sees it. A trait so that a test can refuse a
/// read or count the calls.
pub trait Host {
    /// The one identity of `path`: absolute, without `.`, `..` or symbolic links.
    ///
    /// # Errors
    ///
    /// The I/O error when `path` names nothing.
    fn canonical(&self, path: &Path) -> io::Result<PathBuf>;

    /// The bytes of the file at `path`.
    ///
    /// # Errors
    ///
    /// The I/O error when it cannot be read.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;

    /// The names of the entries of the directory `dir`, exactly as it spells them.
    ///
    /// # Errors
    ///
    /// The I/O error when it cannot be listed.
    fn names(&self, dir: &Path) -> io::Result<Vec<OsString>>;

    /// Whether `path` is a file (and not a directory).
    fn is_file(&self, path: &Path) -> bool;

    /// When the file at `path` was last written, and its length: `None` when that
    /// cannot be told, and for a file that is not a file of a disk.
    fn stamp(&self, path: &Path) -> Option<Stamp>;
}

/// The file system of the machine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Disk;

impl Host for Disk {
    fn canonical(&self, path: &Path) -> io::Result<PathBuf> {
        path.canonicalize()
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        fs::read(path)
    }

    fn names(&self, dir: &Path) -> io::Result<Vec<OsString>> {
        // An entry that fails to read mid-iteration is skipped: `flatten` drops it.
        Ok(fs::read_dir(dir)?
            .flatten()
            .map(|entry| entry.file_name())
            .collect())
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn stamp(&self, path: &Path) -> Option<Stamp> {
        let known = fs::metadata(path).ok();
        known.and_then(|known| {
            let written = known.modified().ok();
            written.map(|written| (written, known.len(), identity(&known)))
        })
    }
}

/// How long ago a file must have been written for its stamp to be taken for it:
/// a clock that counts coarsely gives two writings in a row one time, and a file
/// written again to the same length would then be taken for what it was.
const SETTLED: Duration = Duration::from_secs(2);

/// The files a [`Remembered`] host read, by path: each with its stamp when it was
/// read.
#[derive(Debug, Default)]
pub struct Files(BTreeMap<PathBuf, (Stamp, Vec<u8>)>);

/// A host that reads a file once: at the next check of the program, a file whose
/// stamp is what it was is not read again (STORIES.md US-161 read every file at
/// each check, to see whether it changed). A file is remembered only when it was
/// written [`SETTLED`] ago or more, and a host that gives no stamp for a file (an
/// editor's open document) has it read every time. Within one check, where a path
/// leads is asked once.
pub struct Remembered<'a> {
    host: &'a dyn Host,
    files: &'a RefCell<Files>,
    places: RefCell<BTreeMap<PathBuf, PathBuf>>,
}

impl<'a> Remembered<'a> {
    /// `host`, for one check of a program, with what the checks before read.
    #[must_use]
    pub fn new(host: &'a dyn Host, files: &'a RefCell<Files>) -> Self {
        Self {
            host,
            files,
            places: RefCell::default(),
        }
    }
}

impl Host for Remembered<'_> {
    fn canonical(&self, path: &Path) -> io::Result<PathBuf> {
        let known = self.places.borrow().get(path).cloned();
        if let Some(place) = known {
            return Ok(place);
        }
        let place = self.host.canonical(path)?;
        let mut places = self.places.borrow_mut();
        places.insert(path.to_path_buf(), place.clone());
        Ok(place)
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let stamp = self.host.stamp(path);
        let mut files = self.files.borrow_mut();
        let kept = files.0.get(path);
        let kept = kept.filter(|(was, _)| Some(*was) == stamp);
        if let Some((_, bytes)) = kept {
            return Ok(bytes.clone());
        }
        files.0.remove(path);
        let bytes = self.host.read(path)?;
        let settled = stamp.filter(|(written, ..)| {
            let age = SystemTime::now().duration_since(*written);
            age.is_ok_and(|age| age >= SETTLED)
        });
        files
            .0
            .extend(settled.map(|stamp| (path.to_path_buf(), (stamp, bytes.clone()))));
        Ok(bytes)
    }

    fn names(&self, dir: &Path) -> io::Result<Vec<OsString>> {
        self.host.names(dir)
    }

    fn is_file(&self, path: &Path) -> bool {
        self.host.is_file(path)
    }

    fn stamp(&self, path: &Path) -> Option<Stamp> {
        self.host.stamp(path)
    }
}
