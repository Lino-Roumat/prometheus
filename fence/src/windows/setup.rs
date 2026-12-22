//! Turning the fence on and off. Both are done by the helper program with an administrator's yes, which
//! Windows asks for in its own window.

use super::api::{descriptor, myself, ok, other, wide};
use super::{accounts, wall};
use crate::{GROUP, VERSION, WITHOUT_INTERNET, WITH_INTERNET};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{fs, io, mem};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_CANCELLED},
    Security::SECURITY_ATTRIBUTES,
    Storage::FileSystem::CreateDirectoryW,
    System::Threading::*,
    UI::{Shell::*, WindowsAndMessaging::SW_HIDE},
};

/// What Prometheus must keep to start programs in the fence.
#[derive(Serialize, Deserialize, Clone)]
pub struct Passwords {
    pub offline: String,
    pub online: String,
}

/// From Prometheus to the helper, through a file that only the person and administrators can read.
#[derive(Serialize, Deserialize)]
struct Asked {
    person: String,
    passwords: Passwords,
}

/// Written by the helper when everything is in place.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
pub struct Ready {
    pub version: u32,
    pub offline: String,
    pub online: String,
    pub group: String,
}

pub fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into())).join(r"Prometheus\fence")
}

/// `None` when it was never set up, or the accounts are gone.
pub fn ready() -> Option<Ready> {
    let r: Ready = serde_json::from_slice(&fs::read(dir().join("ready.json")).ok()?).ok()?;
    let same = |name: &str, sid: &str| accounts::find(name).as_deref() == Some(sid);
    (r.version == VERSION && same(WITHOUT_INTERNET, &r.offline) && same(WITH_INTERNET, &r.online) && same(GROUP, &r.group)).then_some(r)
}

/// Asks Windows for an administrator and waits until the helper is done. `Ok(false)` when the person said no.
fn as_administrator(helper: &Path, what: &str) -> io::Result<bool> {
    unsafe {
        let (verb, file, words) = (wide("runas"), wide(helper), wide(what));
        let mut run: SHELLEXECUTEINFOW = mem::zeroed();
        run.cbSize = mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        run.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        run.lpVerb = verb.as_ptr();
        run.lpFile = file.as_ptr();
        run.lpParameters = words.as_ptr();
        run.nShow = SW_HIDE;
        if ShellExecuteExW(&mut run) == 0 {
            let why = io::Error::last_os_error();
            return if why.raw_os_error() == Some(ERROR_CANCELLED as i32) { Ok(false) } else { Err(why) };
        }
        WaitForSingleObject(run.hProcess, INFINITE);
        let mut code = 1;
        GetExitCodeProcess(run.hProcess, &mut code);
        CloseHandle(run.hProcess);
        if code == 0 { Ok(true) } else { Err(other(format!("the helper ended with {code}"))) }
    }
}

/// Turns the fence on. `private` is a folder of the person's own for passing the passwords on.
pub fn turn_on(helper: &Path, private: &Path) -> io::Result<Option<Passwords>> {
    let passwords = Passwords { offline: accounts::password()?, online: accounts::password()? };
    let (ask, trouble) = (private.join("fence-setup.json"), private.join("fence-setup.txt"));
    let _ = fs::remove_file(&trouble);
    fs::write(&ask, serde_json::to_vec(&Asked { person: myself()?, passwords: passwords.clone() })?)?;
    let done = as_administrator(helper, &format!("setup \"{}\"", ask.display()));
    let _ = fs::remove_file(&ask);
    match done {
        Ok(yes) => Ok(yes.then_some(passwords)),
        Err(e) => Err(fs::read_to_string(&trouble).map(other).unwrap_or(e)),
    }
}

/// `Ok(false)` when the person said no to Windows' question.
pub fn turn_off(helper: &Path) -> io::Result<bool> {
    as_administrator(helper, "remove")
}

/// In the helper, as an administrator.
pub fn set_up(ask: &Path) -> i32 {
    let done = fs::read(ask).and_then(|a| Ok(serde_json::from_slice::<Asked>(&a)?)).and_then(|a| everything(&a));
    match done {
        Ok(()) => 0,
        Err(e) => {
            let _ = fs::write(ask.with_extension("txt"), e.to_string());
            1
        }
    }
}

fn everything(a: &Asked) -> io::Result<()> {
    let offline = accounts::make(WITHOUT_INTERNET, "Runs programs for Prometheus, without internet", &a.passwords.offline)?;
    let online = accounts::make(WITH_INTERNET, "Runs programs for Prometheus that you allowed on the internet", &a.passwords.online)?;
    let group = accounts::make_group(GROUP, "The accounts that run programs for Prometheus", &[&offline, &online])?;
    wall::build(&offline, &online)?;
    // The person looks after this folder without an administrator from now on. The group can only read it.
    let folder = dir();
    fs::create_dir_all(folder.parent().unwrap_or(&folder))?;
    let rights = format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;{})(A;OICI;0x1200a9;;;{group})", a.person);
    let sa = SECURITY_ATTRIBUTES { nLength: mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: descriptor(&rights)?, bInheritHandle: 0 };
    if folder.exists() {
        // what is there may have been made by someone else, or belong to accounts that are gone
        fs::remove_dir_all(&folder)?;
    }
    ok(unsafe { CreateDirectoryW(wide(&folder).as_ptr(), &sa) }, "make the fence's folder")?;
    let ready = Ready { version: VERSION, offline, online, group };
    fs::write(folder.join("ready.json"), serde_json::to_vec(&ready)?)
}

/// In the helper, as an administrator. Goes on when one part fails, to leave as little as possible.
pub fn take_down() -> i32 {
    let done = [accounts::remove(WITHOUT_INTERNET), accounts::remove(WITH_INTERNET), accounts::remove_group(GROUP), wall::take_down(), if dir().exists() { fs::remove_dir_all(dir()) } else { Ok(()) }];
    done.iter().any(Result::is_err) as i32
}
