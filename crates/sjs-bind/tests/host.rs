//! A host that remembers what it read (`Remembered`): a file whose stamp is what
//! it was is not read again, a file that was written just now is, and where a
//! path leads is asked once in a check.

use sjs_bind::{Disk, Files, Host, Remembered, Stamp};
use sjs_testkit::fs::TempDir;
use std::cell::RefCell;
use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The disk, counting what is read from it and where paths are asked to lead.
/// The files named have no stamp, as an editor's open documents have none.
#[derive(Default)]
struct Counted {
    reads: RefCell<Vec<PathBuf>>,
    asked: RefCell<Vec<PathBuf>>,
    unstamped: Vec<PathBuf>,
}

impl Host for Counted {
    fn canonical(&self, path: &Path) -> io::Result<PathBuf> {
        self.asked.borrow_mut().push(path.to_path_buf());
        Disk.canonical(path)
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.reads.borrow_mut().push(path.to_path_buf());
        Disk.read(path)
    }

    fn names(&self, dir: &Path) -> io::Result<Vec<OsString>> {
        Disk.names(dir)
    }

    fn is_file(&self, path: &Path) -> bool {
        Disk.is_file(path)
    }

    fn stamp(&self, path: &Path) -> Option<Stamp> {
        let stamped = !self.unstamped.iter().any(|open| open == path);
        stamped.then(|| Disk.stamp(path)).flatten()
    }
}

/// Writes a file as if it had been written `ago` seconds ago.
fn written(dir: &TempDir, name: &str, text: &str, ago: u64) -> PathBuf {
    let path = dir.write(name, text).expect("a file");
    let file = File::options().write(true).open(&path).expect("the file");
    let then = SystemTime::now() - Duration::from_secs(ago);
    file.set_modified(then).expect("a time");
    path
}

#[test]
fn a_file_that_is_as_it_was_is_read_once_and_one_that_changed_is_read_again() {
    let dir = TempDir::new("remembered").expect("a temporary directory");
    let old = written(&dir, "old.js", "one\n", 60);
    let fresh = written(&dir, "fresh.js", "new\n", 0);
    let open = written(&dir, "open.js", "open\n", 60);
    let disk = Counted {
        unstamped: vec![open.clone()],
        ..Counted::default()
    };
    let files = RefCell::new(Files::default());
    let reads = |path: &Path| {
        disk.reads
            .borrow()
            .iter()
            .filter(|read| *read == path)
            .count()
    };
    // Each check has a host of its own, with the files of the checks before.
    for _ in 0..3 {
        let host = Remembered::new(&disk, &files);
        assert_eq!(host.read(&old).expect("read"), b"one\n");
        assert_eq!(host.read(&fresh).expect("read"), b"new\n");
        assert_eq!(host.read(&open).expect("read"), b"open\n");
    }
    assert_eq!(reads(&old), 1, "written long ago, and as it was");
    assert_eq!(
        reads(&fresh),
        3,
        "written just now: its time may not tell it"
    );
    assert_eq!(reads(&open), 3, "no stamp, no memory");

    // Written again, to another length or at another time: read again, once.
    written(&dir, "old.js", "another\n", 50);
    let host = Remembered::new(&disk, &files);
    assert_eq!(host.read(&old).expect("read"), b"another\n");
    assert_eq!(host.read(&old).expect("read"), b"another\n");
    written(&dir, "old.js", "an other\n", 40);
    assert_eq!(host.read(&old).expect("read"), b"an other\n");
    assert_eq!(reads(&old), 3);

    // A file that is gone is an error, and is read when it is back.
    std::fs::remove_file(&old).expect("removed");
    assert!(host.read(&old).is_err());
    written(&dir, "old.js", "an other\n", 40);
    assert_eq!(host.read(&old).expect("read"), b"an other\n");
    assert_eq!(reads(&old), 5);

    // What else is asked is the host's to say.
    assert!(host.is_file(&fresh) && !host.is_file(dir.path()));
    assert_eq!(host.names(dir.path()).expect("names").len(), 3);
    assert_eq!(host.stamp(&open), None);
    assert_eq!(host.stamp(&fresh), Disk.stamp(&fresh));
    assert_eq!(Disk.stamp(&dir.path().join("none.js")), None);
}

#[test]
fn where_a_path_leads_is_asked_once_in_a_check() {
    let dir = TempDir::new("remembered").expect("a temporary directory");
    let file = written(&dir, "a.js", "a\n", 0);
    let disk = Counted::default();
    let files = RefCell::new(Files::default());
    let host = Remembered::new(&disk, &files);
    let place = host.canonical(&file).expect("a place");
    assert_eq!(host.canonical(&file).expect("a place"), place);
    assert!(host.canonical(&dir.path().join("none.js")).is_err());
    assert!(host.canonical(&dir.path().join("none.js")).is_err());
    assert_eq!(
        disk.asked.borrow().len(),
        3,
        "what leads nowhere is asked again"
    );
    // The next check asks again: a link may lead elsewhere by then.
    let host = Remembered::new(&disk, &files);
    assert_eq!(host.canonical(&file).expect("a place"), place);
    assert_eq!(disk.asked.borrow().len(), 4);
}

#[cfg(unix)]
#[test]
fn a_file_put_in_the_place_of_another_with_its_length_and_its_time_is_read() {
    let dir = TempDir::new("remembered").expect("a temporary directory");
    let path = written(&dir, "a.js", "one\n", 60);
    let at = std::fs::metadata(&path)
        .and_then(|known| known.modified())
        .expect("its time");
    let disk = Counted::default();
    let files = RefCell::new(Files::default());
    let host = Remembered::new(&disk, &files);
    assert_eq!(host.read(&path).expect("read"), b"one\n");
    assert_eq!(host.read(&path).expect("read"), b"one\n");
    assert_eq!(disk.reads.borrow().len(), 1);

    // Another file moved over it, as `cp -p` and `rsync -t` leave one: the same
    // length, the same time.
    let other = dir.write("b.js", "two\n").expect("a file");
    let file = File::options().write(true).open(&other).expect("the file");
    file.set_modified(at).expect("a time");
    drop(file);
    std::fs::rename(&other, &path).expect("moved over");
    assert_eq!(host.read(&path).expect("read"), b"two\n");

    // And written where it is, its time put back.
    std::fs::write(&path, "six\n").expect("written");
    let file = File::options().write(true).open(&path).expect("the file");
    file.set_modified(at).expect("a time");
    drop(file);
    assert_eq!(host.read(&path).expect("read"), b"six\n");
    assert_eq!(host.read(&path).expect("read"), b"six\n");
    assert_eq!(disk.reads.borrow().len(), 3);
}
