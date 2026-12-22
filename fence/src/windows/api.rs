//! Small helpers around Windows' own functions.

use std::{ffi::c_void, io, os::windows::ffi::OsStrExt, path::Path, ptr};
use windows_sys::Win32::{Foundation::*, Security::Authorization::*, Security::*, System::Threading::*};

pub fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

/// Windows says 0 when something failed, and keeps the reason.
pub fn ok(result: i32, what: &str) -> io::Result<()> {
    if result != 0 {
        return Ok(());
    }
    Err(because(io::Error::last_os_error(), what))
}

/// Other functions give the reason itself, and 0 when all went well.
pub fn zero(problem: u32, what: &str) -> io::Result<()> {
    if problem == 0 {
        return Ok(());
    }
    Err(because(io::Error::from_raw_os_error(problem as i32), what))
}

fn because(e: io::Error, what: &str) -> io::Error {
    io::Error::new(e.kind(), format!("{what}: {e}"))
}

pub fn other(what: impl Into<String>) -> io::Error {
    io::Error::other(what.into())
}

pub unsafe fn text(from: *const u16) -> String {
    let len = (0..).take_while(|i| *from.add(*i) != 0).count();
    String::from_utf16_lossy(std::slice::from_raw_parts(from, len))
}

/// An identifier of an account, in memory that Windows gave.
pub struct Sid(pub PSID);

impl Sid {
    pub fn read(text: &str) -> io::Result<Sid> {
        let mut out: PSID = ptr::null_mut();
        ok(unsafe { ConvertStringSidToSidW(wide(text).as_ptr(), &mut out) }, "read an identifier")?;
        Ok(Sid(out))
    }
}

impl Drop for Sid {
    fn drop(&mut self) {
        unsafe { LocalFree(self.0) };
    }
}

pub unsafe fn sid_text(sid: PSID) -> io::Result<String> {
    let mut out: *mut u16 = ptr::null_mut();
    ok(ConvertSidToStringSidW(sid, &mut out), "write an identifier")?;
    let said = text(out);
    LocalFree(out.cast());
    Ok(said)
}

/// Rights written in Windows' short form. Kept until the process ends: there are only a few.
pub fn descriptor(sddl: &str) -> io::Result<PSECURITY_DESCRIPTOR> {
    let mut out: PSECURITY_DESCRIPTOR = ptr::null_mut();
    ok(unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(sddl).as_ptr(), 1, &mut out, ptr::null_mut()) }, "read rights")?;
    Ok(out)
}

pub unsafe fn token_info(token: HANDLE, class: TOKEN_INFORMATION_CLASS) -> io::Result<Vec<u64>> {
    let mut size = 0;
    GetTokenInformation(token, class, ptr::null_mut(), 0, &mut size);
    let mut data = vec![0u64; size as usize / 8 + 1];
    ok(GetTokenInformation(token, class, data.as_mut_ptr().cast(), size, &mut size), "read a token")?;
    Ok(data)
}

/// The account this process runs as.
pub fn myself() -> io::Result<String> {
    unsafe {
        let mut token: HANDLE = ptr::null_mut();
        ok(OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token), "own token")?;
        let user = token_info(token, TokenUser);
        CloseHandle(token);
        sid_text((*(user?.as_ptr() as *const TOKEN_USER)).User.Sid)
    }
}

pub fn void<T>(of: &T) -> *const c_void {
    (of as *const T).cast()
}

/// Without the `\\?\` that programs can't deal with.
pub fn plain(p: &Path) -> String {
    let s = p.to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).trim_end_matches('\\').to_string()
}
