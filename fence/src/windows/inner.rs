//! The second half of a start, as one of the accounts: gives up nearly every right that is left, then
//! starts the real program. Windows only lets a process narrow its own rights, so it takes two halves.

use super::api::*;
use super::outer::{block, var};
use super::rights::{allow, give, CHANGE};
use crate::key;
use std::{io, mem, ptr};
use windows_sys::Win32::{
    Foundation::*,
    Security::*,
    System::{Console::*, Diagnostics::Debug::*, Threading::*},
};

pub fn run() -> i32 {
    match start() {
        Ok(code) => code,
        Err(e) => {
            println!("The fence could not start this: {e}");
            125
        }
    }
}

/// A token that can only write where the account may write AND one of these identifiers may.
unsafe fn narrowed(sid: &str) -> io::Result<HANDLE> {
    let mut own: HANDLE = ptr::null_mut();
    ok(OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT, &mut own), "own token")?;
    let groups = token_info(own, TokenGroups)?;
    let groups = &*(groups.as_ptr() as *const TOKEN_GROUPS);
    let groups = std::slice::from_raw_parts(groups.Groups.as_ptr(), groups.GroupCount as usize);
    // stands for this one sign-in
    let login = groups.iter().find(|g| g.Attributes & 0xC000_0000 == 0xC000_0000).ok_or_else(|| other("no sign-in"))?.Sid;

    let (everyone, common, project) = (Sid::read("S-1-1-0")?, Sid::read(key::COMMON)?, Sid::read(sid)?);
    let only = [everyone.0, login, common.0, project.0].map(|s| SID_AND_ATTRIBUTES { Sid: s, Attributes: 0 });
    let mut narrow: HANDLE = ptr::null_mut();
    let t = if var("FENCE_LINE")?.contains(" check ") { String::new() } else { var("FENCE_TRY").unwrap_or_default() };
    if !t.is_empty() {
        let me = Sid::read(&myself()?)?;
        let more: Vec<Sid> = ["S-1-5-11", "S-1-5-4", "S-1-2-0", "S-1-5-32-545", "S-1-5-12", "S-1-5-18", "S-1-5-113", "S-1-5-15", "S-1-5-64-10"].iter().map(|s| Sid::read(s).unwrap()).collect();
        let mut all: Vec<SID_AND_ATTRIBUTES> = only.to_vec();
        let plain = |s| SID_AND_ATTRIBUTES { Sid: s, Attributes: 0 };
        let mut flags = DISABLE_MAX_PRIVILEGE | WRITE_RESTRICTED;
        let mut off = vec![];
        match t.as_str() {
            "me" => all.push(plain(me.0)),
            "au" => all.push(plain(more[0].0)),
            "all" => { all.push(plain(me.0)); all.extend(more.iter().map(|s| plain(s.0))) }
            "read" => { all.push(plain(me.0)); all.extend(more.iter().map(|s| plain(s.0))); flags = DISABLE_MAX_PRIVILEGE }
            "none" => all.clear(),
            "deny" => { all.clear(); off.push(plain(more[0].0)) }
            "denymore" => { all.clear(); off.extend([more[0].0, more[1].0, more[2].0, more[6].0].map(plain)) }
            "users" => { all.clear(); off.extend([more[0].0, more[3].0].map(plain)) }
            "bare" => { all.clear(); flags = 0 }
            "asis" => { return Ok(own) }
            "priv" => flags = WRITE_RESTRICTED,
            _ => {}
        }
        ok(CreateRestrictedToken(own, flags, off.len() as u32, off.as_ptr(), 0, ptr::null(), all.len() as u32, if all.is_empty() { ptr::null() } else { all.as_ptr() }, &mut narrow), "try")?;
        return Ok(narrow);
    }
    ok(CreateRestrictedToken(own, DISABLE_MAX_PRIVILEGE | WRITE_RESTRICTED, 0, ptr::null(), 0, ptr::null(), only.len() as u32, only.as_ptr(), &mut narrow), "narrow the token")?;
    // programs must be able to use the pipes and events they make themselves
    let sd = descriptor(&format!("D:(A;;GA;;;{})(A;;GA;;;{})(A;;GA;;;{sid})(A;;GA;;;SY)", myself()?, sid_text(login)?))?;
    let (mut there, mut acl, mut usual) = (0, ptr::null_mut(), 0);
    ok(GetSecurityDescriptorDacl(sd, &mut there, &mut acl, &mut usual), "usual rights")?;
    let rights = TOKEN_DEFAULT_DACL { DefaultDacl: acl };
    ok(SetTokenInformation(narrow, TokenDefaultDacl, void(&rights), mem::size_of_val(&rights) as u32), "set the usual rights")?;
    Ok(narrow)
}

/// Some programs ask Windows for the account's own folder for settings instead of the environment.
fn open_settings() {
    let mut token: HANDLE = ptr::null_mut();
    let mut path = [0u16; 512];
    let mut size = path.len() as u32;
    let found = unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token);
        let found = windows_sys::Win32::UI::Shell::GetUserProfileDirectoryW(token, path.as_mut_ptr(), &mut size);
        CloseHandle(token);
        found
    };
    if found != 0 {
        let folder = format!(r"{}\AppData", unsafe { text(path.as_ptr()) });
        let _ = give(&folder, &[allow(key::COMMON, CHANGE, true)]);
    }
}

fn start() -> io::Result<i32> {
    let (line, folder, sid) = (var("FENCE_LINE")?, var("FENCE_FOLDER")?, var("FENCE_SID")?);
    open_settings();
    unsafe {
        // a program that can't start must say so, not wait behind an invisible message box
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        let narrow = narrowed(&sid)?;
        let mut given: STARTUPINFOW = mem::zeroed();
        GetStartupInfoW(&mut given);
        let mut start: STARTUPINFOW = mem::zeroed();
        start.cb = mem::size_of::<STARTUPINFOW>() as u32;
        start.lpDesktop = given.lpDesktop;
        start.dwFlags = STARTF_USESTDHANDLES;
        start.hStdOutput = GetStdHandle(STD_OUTPUT_HANDLE);
        start.hStdError = GetStdHandle(STD_ERROR_HANDLE);
        // nobody is there to type: a program that asks gets the end of its input
        let nothing = std::fs::File::open("NUL")?;
        start.hStdInput = std::os::windows::io::AsRawHandle::as_raw_handle(&nothing);
        for handle in [start.hStdInput, start.hStdOutput, start.hStdError] {
            SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT);
        }
        let environment = block(std::env::vars().filter(|(k, _)| !k.to_uppercase().starts_with("FENCE_")));
        let mut child: PROCESS_INFORMATION = mem::zeroed();
        let mut line = wide(&line);
        let how = CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT;
        let made = CreateProcessAsUserW(narrow, ptr::null(), line.as_mut_ptr(), ptr::null(), ptr::null(), 1, how, environment.as_ptr().cast(), wide(&folder).as_ptr(), &start, &mut child);
        ok(made, "start the program")?;
        WaitForSingleObject(child.hProcess, INFINITE);
        let mut code = 1;
        GetExitCodeProcess(child.hProcess, &mut code);
        Ok(code as i32)
    }
}
