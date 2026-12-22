//! Finding and opening the model apps installed on this PC.

use crate::problem::{Problem, Result};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// The first of these files that exists. `%NAME%` stands for a Windows folder such as `%LOCALAPPDATA%`.
pub fn find(places: &[&str]) -> Option<PathBuf> {
    places.iter().filter_map(|p| expand(p)).find(|p| p.is_file())
}

fn expand(p: &str) -> Option<PathBuf> {
    let Some(rest) = p.strip_prefix('%') else { return Some(p.into()) };
    let (name, rest) = rest.split_once('%')?;
    let folder = std::env::var_os(name)?;
    let mut path = PathBuf::from(folder);
    path.extend(rest.split('\\').filter(|s| !s.is_empty()));
    Some(path)
}

/// A program the person can run by name from any folder.
pub fn on_path(name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(&file)).find(|p| p.is_file())
}

/// Where Windows says a program is installed, whatever folder the person chose.
#[cfg(windows)]
pub fn installed_as(name: &str, exe: &str) -> Option<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{name}");
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| {
        let folder: String = winreg::RegKey::predef(root).open_subkey(&key).ok()?.get_value("InstallLocation").ok()?;
        let path = PathBuf::from(folder.trim_matches('"')).join(exe);
        path.is_file().then_some(path)
    })
}

#[cfg(not(windows))]
pub fn installed_as(_name: &str, _exe: &str) -> Option<PathBuf> {
    None
}

/// Starts a program that keeps running on its own, without a black window.
pub fn open(program: &PathBuf, args: &[&str]) -> Result<()> {
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c.spawn().map(|_| ()).map_err(|e| Problem::new("cannot_start").detail(e.to_string()))
}
