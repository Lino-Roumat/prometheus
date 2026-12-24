//! The first half of a start, as the person: makes a desktop nobody sees, starts `inner` as one of the
//! accounts, and passes on what the program writes. When this process ends, everything inside ends too.

use super::api::*;
use super::rights::{allow, give_open};
use super::{accounts, marks, names, setup, shown};
use crate::{env, key, WITHOUT_INTERNET, WITH_INTERNET};
use std::collections::BTreeMap;
use std::os::windows::io::FromRawHandle;
use std::{fs::File, io, mem, ptr};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::SE_WINDOW_OBJECT, *},
    System::{Console::*, JobObjects::*, StationsAndDesktops::*, Threading::*},
};

/// The least that lets a program start here: no clipboard, no pictures of the screen, no closing Windows.
const STATION: u32 = 0x0002_0163;
const DESKTOP: &str = "prometheus-fence";

pub fn var(name: &str) -> io::Result<String> {
    std::env::var(name).map_err(|_| other(format!("{name} is missing")))
}

/// `NAME=value` one after the other, as Windows wants it.
pub fn block(all: impl IntoIterator<Item = (String, String)>) -> Vec<u16> {
    let mut lines: Vec<String> = all.into_iter().filter(|(_, v)| !v.contains('\0')).map(|(k, v)| format!("{k}={v}")).collect();
    lines.sort_by_key(|l| l.to_uppercase());
    let mut out: Vec<u16> = lines.iter().flat_map(wide).collect();
    out.push(0);
    out
}

/// The invisible desktop, by its full name. It is there as long as this process.
unsafe fn desktop(group: &str) -> io::Result<Vec<u16>> {
    let station = GetProcessWindowStation();
    let mut name = [0u16; 128];
    ok(GetUserObjectInformationW(station, UOI_NAME, name.as_mut_ptr().cast(), 256, ptr::null_mut()), "find the window station")?;
    let rights = format!("D:(A;;GA;;;{group})(A;;GA;;;{})(A;;GA;;;{})S:(ML;;NW;;;LW)", key::COMMON, myself()?);
    let sa = SECURITY_ATTRIBUTES { nLength: mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: descriptor(&rights)?, bInheritHandle: 0 };
    let made = CreateDesktopW(wide(DESKTOP).as_ptr(), ptr::null(), ptr::null(), 0, GENERIC_ALL, &sa);
    ok(!made.is_null() as i32, "make the desktop")?;
    give_open(station, SE_WINDOW_OBJECT, &[allow(group, STATION, false), allow(key::COMMON, STATION, false)])?;
    Ok(wide(format!("{}\\{DESKTOP}", text(name.as_ptr()))))
}

/// Reads what to do from FENCE_... in its environment, see `Fence::command`.
pub fn run() -> i32 {
    match start() {
        Ok(code) => code,
        Err(e) => {
            println!("The fence could not start this: {e}");
            125
        }
    }
}

fn start() -> io::Result<i32> {
    let ready = setup::ready().ok_or_else(|| other("it is not turned on"))?;
    let (online, password) = (var("FENCE_INTERNET")? == "1", var("FENCE_PASSWORD")?);
    let (home, exe) = (var("FENCE_HOME")?, std::env::current_exe()?);
    let account = if online { WITH_INTERNET } else { WITHOUT_INTERNET };
    if accounts::find(account).is_none() {
        return Err(other("its account is gone"));
    }
    let person = std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))).collect();
    let (low, seen) = (var("FENCE_LOW")? == "1", var("FENCE_SEEN")? != "No");
    let mut inside = env::build(&person, account, &home, seen);
    for name in ["FENCE_LINE", "FENCE_FOLDER", "FENCE_SID", "FENCE_LOW", "FENCE_SEEN"] {
        inside.insert(name.into(), var(name)?);
    }
    let (key, project) = (var("FENCE_KEY")?, var("FENCE_PROJECT")?);
    let marked = if low { Some(marks::put(&key, &[&project, &home])?) } else { None };
    let open = if seen { Some(shown::open(&ready.group)?) } else { None };
    let code = unsafe { sign_in(&ready, account, &password, &exe, inside) };
    if open.is_some() {
        drop(open);
        shown::clear(&ready.group)?;
    }
    if marked.is_some() {
        drop(marked);
        marks::clear(&key, &[&project, &home])?;
    }
    code
}

/// Starts `inner` as the account, and waits until everything is over.
unsafe fn sign_in(ready: &setup::Ready, account: &str, password: &str, exe: &std::path::Path, inside: BTreeMap<String, String>) -> io::Result<i32> {
    let mut place = desktop(&ready.group)?;
    names::open_to(&[key::COMMON, &ready.group])?;

    let (mut read, mut write): (HANDLE, HANDLE) = (ptr::null_mut(), ptr::null_mut());
    let inherit = SECURITY_ATTRIBUTES { nLength: mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: ptr::null_mut(), bInheritHandle: 1 };
    ok(windows_sys::Win32::System::Pipes::CreatePipe(&mut read, &mut write, &inherit, 0), "make a pipe")?;
    ok(SetHandleInformation(read, HANDLE_FLAG_INHERIT, 0), "keep one end of the pipe")?;

    let mut start: STARTUPINFOW = mem::zeroed();
    start.cb = mem::size_of::<STARTUPINFOW>() as u32;
    start.dwFlags = STARTF_USESTDHANDLES;
    start.hStdOutput = write;
    start.hStdError = write;
    start.lpDesktop = place.as_mut_ptr();
    let mut line = wide(format!("\"{}\" inner", exe.display()));
    let environment = block(inside);
    let mut child: PROCESS_INFORMATION = mem::zeroed();
    let how = CREATE_NO_WINDOW | CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT;
    let made = CreateProcessWithLogonW(
        wide(account).as_ptr(), wide(".").as_ptr(), wide(password).as_ptr(), LOGON_WITH_PROFILE, ptr::null(), line.as_mut_ptr(), how,
        environment.as_ptr().cast(), wide(setup::dir()).as_ptr(), &start, &mut child,
    );
    ok(made, "sign in the account")?;

    // It has more rights than what it starts, so nobody inside may touch it, not even its own account.
    let closed = descriptor(&format!("D:P(A;;GA;;;SY)(A;;GA;;;{})(A;;0x100000;;;OW)", myself()?))?;
    for one in [child.hProcess, child.hThread] {
        ok(SetKernelObjectSecurity(one, DACL_SECURITY_INFORMATION, closed), "close the first half")?;
    }

    let job = CreateJobObjectW(ptr::null(), ptr::null());
    let mut limit: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = mem::zeroed();
    limit.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let kept = ok(SetInformationJobObject(job, JobObjectExtendedLimitInformation, void(&limit), mem::size_of_val(&limit) as u32), "limit the job")
        .and_then(|()| ok(AssignProcessToJobObject(job, child.hProcess), "put it in the job"));
    if let Err(e) = kept {
        TerminateProcess(child.hProcess, 1);
        return Err(e);
    }
    ResumeThread(child.hThread);
    CloseHandle(write);

    let reader = std::thread::spawn({
        let read = read as usize;
        move || drop(io::copy(&mut File::from_raw_handle(read as *mut _), &mut Straight(File::from_raw_handle(GetStdHandle(STD_OUTPUT_HANDLE)))))
    });
    // Prometheus is watched too: when it crashes, nothing may go on
    let parent = var("FENCE_PARENT").ok().and_then(|p| p.parse().ok()).map_or(ptr::null_mut(), |p| OpenProcess(PROCESS_SYNCHRONIZE, 0, p));
    let both = [child.hProcess, parent];
    WaitForMultipleObjects(if parent.is_null() { 1 } else { 2 }, both.as_ptr(), 0, INFINITE);
    let mut code = 1;
    GetExitCodeProcess(child.hProcess, &mut code);
    CloseHandle(job);
    let _ = reader.join();
    Ok(code as i32)
}

/// Rust's own `stdout` waits for whole lines, which would hide a question or a progress bar.
struct Straight(File);

impl io::Write for Straight {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
