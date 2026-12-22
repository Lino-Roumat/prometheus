//! Programs that may use the internet run at Windows' lowest level of trust, where everything without a mark
//! is closed to writing, whatever its rights say. The mark is only there while such a program runs, because
//! Windows also gives little trust to a program that is started from a marked file, even by the person.

use super::api::{descriptor, wide};
use super::setup;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::{fs, io};
use windows_sys::Win32::{Security::*, Storage::FileSystem::FILE_SHARE_READ};

const WORKERS: usize = 6;

/// Held by each program with internet for as long as it runs. Its file also tells that marks may be left.
pub struct Held(#[allow(dead_code)] fs::File);

fn sign(key: &str) -> PathBuf {
    setup::dir().join("homes").join(format!("{key}.online"))
}

/// Marks the project and its private folder.
pub fn put(key: &str, folders: &[&str]) -> io::Result<Held> {
    let held = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(FILE_SHARE_READ | 2).open(sign(key))?;
    all(folders, true)?;
    Ok(Held(held))
}

/// Takes the marks away, unless a program still needs them or there are none.
pub fn clear(key: &str, folders: &[&str]) -> io::Result<()> {
    let sign = sign(key);
    if !sign.exists() {
        return Ok(());
    }
    // nobody else has it open, and nobody else can open it now
    let Ok(alone) = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(&sign) else { return Ok(()) };
    all(folders, false)?;
    drop(alone);
    fs::remove_file(sign)
}

struct Work {
    /// Folders to look into, and how many are being looked into now.
    left: Mutex<(Vec<PathBuf>, usize)>,
    more: Condvar,
}

fn all(folders: &[&str], on: bool) -> io::Result<()> {
    let (folder, file) = if on { (descriptor("S:(ML;OICI;NW;;;LW)")?, descriptor("S:(ML;;NW;;;LW)")?) } else { (descriptor("S:")?, descriptor("S:")?) };
    let (folder, file) = (folder as usize, file as usize);
    let set = |path: &Path, how: usize| unsafe { SetFileSecurityW(wide(path).as_ptr(), LABEL_SECURITY_INFORMATION, how as PSECURITY_DESCRIPTOR) != 0 };
    for f in folders {
        // without the first nothing would work; one file that is in use or not ours does no harm
        if !set(Path::new(f), folder) {
            return Err(super::api::other(format!("mark {f}: {}", io::Error::last_os_error())));
        }
    }
    let start = folders.iter().map(|f| PathBuf::from(format!(r"\\?\{f}"))).collect();
    let work = Work { left: Mutex::new((start, 0)), more: Condvar::new() };
    let look = || {
        while let Some(here) = work.next() {
            let mut found = vec![];
            for e in fs::read_dir(&here).into_iter().flatten().flatten() {
                // a link leads elsewhere, and is itself of no use to anyone
                match e.file_type() {
                    Ok(t) if t.is_symlink() => {}
                    Ok(t) if t.is_dir() => {
                        set(&e.path(), folder);
                        found.push(e.path());
                    }
                    _ => drop(set(&e.path(), file)),
                }
            }
            work.done(found);
        }
    };
    std::thread::scope(|s| (0..WORKERS).for_each(|_| drop(s.spawn(look))));
    Ok(())
}

impl Work {
    fn next(&self) -> Option<PathBuf> {
        let mut left = self.left.lock().unwrap();
        loop {
            if let Some(p) = left.0.pop() {
                left.1 += 1;
                return Some(p);
            }
            if left.1 == 0 {
                return None;
            }
            left = self.more.wait(left).unwrap();
        }
    }

    fn done(&self, found: Vec<PathBuf>) {
        let mut left = self.left.lock().unwrap();
        left.0.extend(found);
        left.1 -= 1;
        self.more.notify_all();
    }
}
