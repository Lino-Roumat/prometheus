//! Two steps, because Windows only lets a process narrow its own rights:
//! `outer` (the person's account) starts `inner` as the low-rights account,
//! `inner` narrows itself further and starts the real program.
use std::{env, ffi::c_void, io::Read, mem, os::windows::io::FromRawHandle, ptr};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, *},
    System::{Console::*, Diagnostics::Debug::*, JobObjects::*, Pipes::CreatePipe, StationsAndDesktops::*, Threading::*},
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn ok(result: i32, what: &str) {
    if result == 0 {
        panic!("{what}: {}", std::io::Error::last_os_error());
    }
}

pub fn sid(text: &str) -> PSID {
    let mut out: PSID = ptr::null_mut();
    ok(unsafe { ConvertStringSidToSidW(wide(text).as_ptr(), &mut out) }, "read SID");
    out
}

fn sid_text(sid: PSID) -> String {
    unsafe {
        let mut out: *mut u16 = ptr::null_mut();
        ok(ConvertSidToStringSidW(sid, &mut out), "write SID");
        let len = (0..).take_while(|i| *out.add(*i) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(out, len))
    }
}

fn descriptor(sddl: &str) -> PSECURITY_DESCRIPTOR {
    let mut out: PSECURITY_DESCRIPTOR = ptr::null_mut();
    let made = unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(sddl).as_ptr(), 1, &mut out, ptr::null_mut()) };
    ok(made, "read rights");
    out
}

fn token_info(token: HANDLE, class: TOKEN_INFORMATION_CLASS) -> Vec<u64> {
    unsafe {
        let mut size = 0;
        GetTokenInformation(token, class, ptr::null_mut(), 0, &mut size);
        let mut data = vec![0u64; size as usize / 8 + 1];
        ok(GetTokenInformation(token, class, data.as_mut_ptr().cast(), size, &mut size), "read token");
        data
    }
}

/// Lets the low-rights account start programs on this window station.
unsafe fn open_station(station: HWINSTA, sids: &[PSID], rights: u32) {
    let mut acl: *mut ACL = ptr::null_mut();
    let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
    let read = GetSecurityInfo(station, SE_WINDOW_OBJECT, DACL_SECURITY_INFORMATION, ptr::null_mut(), ptr::null_mut(), &mut acl, ptr::null_mut(), &mut sd);
    assert_eq!(read, 0, "read station rights");
    let entries: Vec<EXPLICIT_ACCESS_W> = sids
        .iter()
        .map(|sid| EXPLICIT_ACCESS_W {
            grfAccessPermissions: rights,
            grfAccessMode: SET_ACCESS,
            grfInheritance: 0,
            Trustee: TRUSTEE_W { TrusteeForm: TRUSTEE_IS_SID, ptstrName: *sid as *mut u16, ..mem::zeroed() },
        })
        .collect();
    let mut new: *mut ACL = ptr::null_mut();
    assert_eq!(SetEntriesInAclW(entries.len() as u32, entries.as_ptr(), acl, &mut new), 0, "add station rights");
    let set = SetSecurityInfo(station, SE_WINDOW_OBJECT, DACL_SECURITY_INFORMATION, ptr::null_mut(), ptr::null_mut(), new, ptr::null());
    assert_eq!(set, 0, "set station rights");
}

/// run <own|shared desktop> <folder> <temp folder> <fence SID>
/// The account and the command come from FENCE_USER, FENCE_USER_SID, FENCE_PASSWORD and FENCE_COMMAND.
pub fn outer(a: &[String]) -> i32 {
    let [desktop, folder, temp, fence_sid] = a else { panic!("four arguments") };
    let var = |n: &str| env::var(n).unwrap_or_else(|_| panic!("{n} is missing"));
    let (user, user_sid, password) = (var("FENCE_USER"), var("FENCE_USER_SID"), var("FENCE_PASSWORD"));
    let command = &var("FENCE_COMMAND");
    let number = |n: &str, usual: u32| env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
    unsafe {
        let mut place = Vec::new();
        if desktop == "own" {
            let station = GetProcessWindowStation();
            let mut name = [0u16; 128];
            let mut size = 0;
            ok(GetUserObjectInformationW(station, UOI_NAME, name.as_mut_ptr().cast(), 256, &mut size), "station name");
            let station_name = String::from_utf16_lossy(&name[..size as usize / 2 - 1]);
            let mut mine: HANDLE = ptr::null_mut();
            ok(OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut mine), "own token");
            let me = token_info(mine, TokenUser);
            let me = sid_text((*(me.as_ptr() as *const TOKEN_USER)).User.Sid);
            let sa = SECURITY_ATTRIBUTES {
                nLength: mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor(&format!("D:(A;;GA;;;{user_sid})(A;;GA;;;{fence_sid})(A;;GA;;;{me})")),
                bInheritHandle: 0,
            };
            // The handle stays open as long as this process, and the desktop with it.
            let made = CreateDesktopW(wide("prometheus-fence").as_ptr(), ptr::null(), ptr::null(), 0, GENERIC_ALL, &sa);
            ok(!made.is_null() as i32, "make desktop");
            open_station(station, &[sid(&user_sid), sid(fence_sid)], number("FENCE_STATION", 0x20123));
            if number("FENCE_NAMES", 1) == 1 {
                crate::names::allow(&[fence_sid, &user_sid]);
            }
            place = wide(&format!("{station_name}\\prometheus-fence"));
        }

        let inherit = SECURITY_ATTRIBUTES { nLength: mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: ptr::null_mut(), bInheritHandle: 1 };
        let (mut read, mut write): (HANDLE, HANDLE) = (ptr::null_mut(), ptr::null_mut());
        ok(CreatePipe(&mut read, &mut write, &inherit, 0), "make pipe");
        ok(SetHandleInformation(read, HANDLE_FLAG_INHERIT, 0), "keep pipe end");

        let mut start: STARTUPINFOW = mem::zeroed();
        start.cb = mem::size_of::<STARTUPINFOW>() as u32;
        start.dwFlags = STARTF_USESTDHANDLES;
        start.hStdOutput = write;
        start.hStdError = write;
        if !place.is_empty() {
            start.lpDesktop = place.as_mut_ptr();
        }
        let exe = env::current_exe().unwrap();
        let mut line = wide(&format!("\"{}\" inner \"{folder}\" \"{temp}\" {fence_sid} {} {}", exe.display(), number("FENCE_NARROW", 1), hex(command)));
        let mut child: PROCESS_INFORMATION = mem::zeroed();
        ok(
            CreateProcessWithLogonW(
                wide(&user).as_ptr(), wide(".").as_ptr(), wide(&password).as_ptr(), LOGON_WITH_PROFILE, ptr::null(),
                line.as_mut_ptr(), CREATE_NO_WINDOW | CREATE_SUSPENDED, ptr::null(), wide(folder).as_ptr(), &start, &mut child,
            ),
            "start as the low-rights account",
        );

        // Everything it starts ends with it.
        let job = CreateJobObjectW(ptr::null(), ptr::null());
        let mut limit: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = mem::zeroed();
        limit.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = mem::size_of_val(&limit) as u32;
        ok(SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limit as *const _ as *const c_void, size), "job limits");
        ok(AssignProcessToJobObject(job, child.hProcess), "put in job");
        ResumeThread(child.hThread);
        CloseHandle(write);

        let reader = std::thread::spawn({
            let read = read as usize;
            move || {
                let mut out = std::fs::File::from_raw_handle(read as *mut _);
                let mut part = [0u8; 4096];
                while let Ok(n) = out.read(&mut part) {
                    if n == 0 { break }
                    print!("{}", String::from_utf8_lossy(&part[..n]));
                }
            }
        });
        if WaitForSingleObject(child.hProcess, number("FENCE_SECONDS", 120) * 1000) != WAIT_OBJECT_0 {
            println!("fence: stopped, out of time");
        }
        let mut code = 0;
        GetExitCodeProcess(child.hProcess, &mut code);
        CloseHandle(job);
        let _ = reader.join();
        code as i32
    }
}

/// inner <folder> <temp folder> <fence SID> <1 to narrow the token> <command line, in hex>
pub fn inner(a: &[String]) -> i32 {
    let [folder, temp, fence_sid, narrowed, command] = a else { panic!("five arguments") };
    unsafe {
        // A program that can't start must say so, not wait behind an invisible message box.
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        let mut own: HANDLE = ptr::null_mut();
        let rights = TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT;
        ok(OpenProcessToken(GetCurrentProcess(), rights, &mut own), "own token");
        let user = token_info(own, TokenUser);
        let user = sid_text((*(user.as_ptr() as *const TOKEN_USER)).User.Sid);
        let groups = token_info(own, TokenGroups);
        let groups = &*(groups.as_ptr() as *const TOKEN_GROUPS);
        let groups = std::slice::from_raw_parts(groups.Groups.as_ptr(), groups.GroupCount as usize);
        let logon = groups.iter().find(|g| g.Attributes & 0xC000_0000 == 0xC000_0000).expect("logon SID").Sid;

        // A write must be allowed for the account AND for one of these.
        let only: Vec<SID_AND_ATTRIBUTES> =
            [sid("S-1-1-0"), logon, sid(fence_sid)].iter().map(|s| SID_AND_ATTRIBUTES { Sid: *s, Attributes: 0 }).collect();
        let mut narrow: HANDLE = ptr::null_mut();
        ok(
            CreateRestrictedToken(own, DISABLE_MAX_PRIVILEGE | WRITE_RESTRICTED, 0, ptr::null(), 0, ptr::null(), only.len() as u32, only.as_ptr(), &mut narrow),
            "narrow token",
        );
        // Programs must be able to use the pipes and events they make themselves.
        let sd = descriptor(&format!("D:(A;;GA;;;{user})(A;;GA;;;{})(A;;GA;;;{fence_sid})(A;;GA;;;SY)", sid_text(logon)));
        let (mut present, mut acl, mut default) = (0, ptr::null_mut(), 0);
        ok(GetSecurityDescriptorDacl(sd, &mut present, &mut acl, &mut default), "default rights");
        let dacl = TOKEN_DEFAULT_DACL { DefaultDacl: acl };
        let size = mem::size_of_val(&dacl) as u32;
        ok(SetTokenInformation(narrow, TokenDefaultDacl, &dacl as *const _ as *const c_void, size), "set default rights");

        for name in ["TEMP", "TMP"] {
            env::set_var(name, temp);
        }
        // The files belong to the person, so git would refuse them.
        env::set_var("GIT_CONFIG_COUNT", "1");
        env::set_var("GIT_CONFIG_KEY_0", "safe.directory");
        env::set_var("GIT_CONFIG_VALUE_0", "*");

        let mut start: STARTUPINFOW = mem::zeroed();
        GetStartupInfoW(&mut start);
        let place = start.lpDesktop;
        start = mem::zeroed();
        start.cb = mem::size_of::<STARTUPINFOW>() as u32;
        start.lpDesktop = place;
        start.dwFlags = STARTF_USESTDHANDLES;
        start.hStdOutput = GetStdHandle(STD_OUTPUT_HANDLE);
        start.hStdError = GetStdHandle(STD_ERROR_HANDLE);
        for handle in [start.hStdOutput, start.hStdError] {
            SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT);
        }
        let mut child: PROCESS_INFORMATION = mem::zeroed();
        let mut line = wide(&unhex(command));
        ok(
            CreateProcessAsUserW(if narrowed == "1" { narrow } else { own }, ptr::null(), line.as_mut_ptr(), ptr::null(), ptr::null(), 1, CREATE_NO_WINDOW, ptr::null(), wide(folder).as_ptr(), &start, &mut child),
            "start the program",
        );
        WaitForSingleObject(child.hProcess, INFINITE);
        let mut code = 0;
        GetExitCodeProcess(child.hProcess, &mut code);
        code as i32
    }
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> String {
    let bytes = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
