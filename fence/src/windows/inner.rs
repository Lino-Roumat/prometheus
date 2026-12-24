//! The second half of a start, as one of the accounts: gives up nearly every right to write, then
//! starts the real program. Windows only lets a process narrow its own rights, so it takes two halves.

use super::api::*;
use super::outer::{block, var};
use super::shown;
use crate::key;
use std::{io, mem, ptr};
use windows_sys::Win32::{
    Foundation::*,
    Security::*,
    System::{Console::*, Diagnostics::Debug::*, Threading::*},
};

/// SE_GROUP_INTEGRITY
const INTEGRITY: u32 = 0x20;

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

    // The account itself is among them for folders that a program makes for itself alone, as Python does with
    // temporary ones. Nothing outside is ever given to the account, only to its group.
    let (everyone, common, project, me) = (Sid::read("S-1-1-0")?, Sid::read(key::COMMON)?, Sid::read(sid)?, Sid::read(&myself()?)?);
    let only = [everyone.0, login, common.0, project.0, me.0].map(|s| SID_AND_ATTRIBUTES { Sid: s, Attributes: 0 });
    let mut narrow: HANDLE = ptr::null_mut();
    ok(CreateRestrictedToken(own, DISABLE_MAX_PRIVILEGE | WRITE_RESTRICTED, 0, ptr::null(), 0, ptr::null(), only.len() as u32, only.as_ptr(), &mut narrow), "narrow the token")?;
    // programs must be able to use the pipes and events they make themselves
    let sd = descriptor(&format!("D:(A;;GA;;;{})(A;;GA;;;{})(A;;GA;;;{sid})(A;;GA;;;SY)", myself()?, sid_text(login)?))?;
    let (mut there, mut acl, mut usual) = (0, ptr::null_mut(), 0);
    ok(GetSecurityDescriptorDacl(sd, &mut there, &mut acl, &mut usual), "usual rights")?;
    let rights = TOKEN_DEFAULT_DACL { DefaultDacl: acl };
    ok(SetTokenInformation(narrow, TokenDefaultDacl, void(&rights), mem::size_of_val(&rights) as u32), "set the usual rights")?;
    Ok(narrow)
}

/// A token at the lowest level of trust, see `marks`.
unsafe fn distrusted() -> io::Result<HANDLE> {
    let mut own: HANDLE = ptr::null_mut();
    ok(OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT, &mut own), "own token")?;
    let mut low: HANDLE = ptr::null_mut();
    ok(CreateRestrictedToken(own, 0, 0, ptr::null(), 0, ptr::null(), 0, ptr::null(), &mut low), "copy the token")?;
    let level = Sid::read("S-1-16-4096")?;
    let label = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: level.0, Attributes: INTEGRITY } };
    ok(SetTokenInformation(low, TokenIntegrityLevel, void(&label), mem::size_of_val(&label) as u32 + GetLengthSid(level.0)), "lower the trust")?;
    Ok(low)
}

fn start() -> io::Result<i32> {
    let (line, folder, sid, seen) = (var("FENCE_LINE")?, var("FENCE_FOLDER")?, var("FENCE_SID")?, var("FENCE_SEEN")?);
    unsafe {
        // a program that can't start must say so, not wait behind an invisible message box
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        let narrow = if var("FENCE_LOW")? == "1" { distrusted()? } else { narrowed(&sid)? };
        let mut given: STARTUPINFOW = mem::zeroed();
        GetStartupInfoW(&mut given);
        let mut start: STARTUPINFOW = mem::zeroed();
        start.cb = mem::size_of::<STARTUPINFOW>() as u32;
        let mut persons = wide(shown::DESKTOP);
        start.lpDesktop = if seen == "No" { given.lpDesktop } else { persons.as_mut_ptr() };
        let nothing = std::fs::File::open("NUL")?;
        // in a text window the person reads and types
        if seen != "Text" {
            start.dwFlags = STARTF_USESTDHANDLES;
            start.hStdOutput = GetStdHandle(STD_OUTPUT_HANDLE);
            start.hStdError = GetStdHandle(STD_ERROR_HANDLE);
            // nobody is there to type: a program that asks gets the end of its input
            start.hStdInput = std::os::windows::io::AsRawHandle::as_raw_handle(&nothing);
            for handle in [start.hStdInput, start.hStdOutput, start.hStdError] {
                SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT);
            }
        }
        let environment = block(std::env::vars().filter(|(k, _)| !k.to_uppercase().starts_with("FENCE_")));
        let mut child: PROCESS_INFORMATION = mem::zeroed();
        let mut line = wide(&line);
        let how = CREATE_UNICODE_ENVIRONMENT | if seen == "Text" { CREATE_NEW_CONSOLE } else { CREATE_NO_WINDOW };
        let made = CreateProcessAsUserW(narrow, ptr::null(), line.as_mut_ptr(), ptr::null(), ptr::null(), (seen != "Text") as i32, how, environment.as_ptr().cast(), wide(&folder).as_ptr(), &start, &mut child);
        ok(made, "start the program")?;
        WaitForSingleObject(child.hProcess, INFINITE);
        let mut code = 1;
        GetExitCodeProcess(child.hProcess, &mut code);
        if seen == "Window" {
            shown::wait_for_the_rest()?;
        }
        Ok(code as i32)
    }
}
