//! Programs find each other through names in a list that Windows keeps per session. Rust's compiler makes one,
//! and the narrowed token isn't allowed to. This opens that list for the fence.
use crate::fence::{ok, sid, wide};
use std::{mem, ptr};
use windows_sys::{
    Wdk::{Foundation::OBJECT_ATTRIBUTES, Storage::FileSystem::NtOpenDirectoryObject},
    Win32::{
        Foundation::*,
        Security::{Authorization::*, *},
        System::{RemoteDesktop::ProcessIdToSessionId, Threading::*, WindowsProgramming::RtlInitUnicodeString},
    },
};

unsafe fn open(rights: u32) -> Result<HANDLE, i32> {
    let mut session = 0;
    ProcessIdToSessionId(GetCurrentProcessId(), &mut session);
    let path = if session == 0 { r"\BaseNamedObjects".into() } else { format!(r"\Sessions\{session}\BaseNamedObjects") };
    let path = wide(&path);
    let mut name: UNICODE_STRING = mem::zeroed();
    RtlInitUnicodeString(&mut name, path.as_ptr());
    let mut what: OBJECT_ATTRIBUTES = mem::zeroed();
    what.Length = mem::size_of::<OBJECT_ATTRIBUTES>() as u32;
    what.ObjectName = &name;
    let mut list: HANDLE = ptr::null_mut();
    match NtOpenDirectoryObject(&mut list, rights, &what) {
        0 => Ok(list),
        problem => Err(problem),
    }
}

const READ_CONTROL: u32 = 0x20000;
const WRITE_DAC: u32 = 0x40000;
/// Look up, find, make names and make lists.
const USE: u32 = 0xF;

pub unsafe fn allow(who: &[&str]) {
    let list = match open(READ_CONTROL | WRITE_DAC) {
        Ok(list) => list,
        Err(problem) => return println!("names: can't be opened to the fence, {problem:x}"),
    };
    let mut acl: *mut ACL = ptr::null_mut();
    let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
    assert_eq!(GetSecurityInfo(list, SE_KERNEL_OBJECT, 4, ptr::null_mut(), ptr::null_mut(), &mut acl, ptr::null_mut(), &mut sd), 0);
    let entries: Vec<EXPLICIT_ACCESS_W> = who
        .iter()
        .map(|w| EXPLICIT_ACCESS_W {
            grfAccessPermissions: USE,
            grfAccessMode: SET_ACCESS,
            grfInheritance: 0,
            Trustee: TRUSTEE_W { TrusteeForm: TRUSTEE_IS_SID, ptstrName: sid(w) as *mut u16, ..mem::zeroed() },
        })
        .collect();
    let mut new: *mut ACL = ptr::null_mut();
    assert_eq!(SetEntriesInAclW(entries.len() as u32, entries.as_ptr(), acl, &mut new), 0);
    println!("names: opened to the fence, {}", SetSecurityInfo(list, SE_KERNEL_OBJECT, 4, ptr::null_mut(), ptr::null_mut(), new, ptr::null()));
}

/// Who may do what now, and whether a person without administrator rights could change it.
pub fn show() -> i32 {
    unsafe {
        let list = open(READ_CONTROL).expect("read the list's rights");
        let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
        assert_eq!(GetSecurityInfo(list, SE_KERNEL_OBJECT, 7, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), &mut sd), 0);
        let mut text: *mut u16 = ptr::null_mut();
        ok(ConvertSecurityDescriptorToStringSecurityDescriptorW(sd, 1, 7, &mut text, ptr::null_mut()), "write rights");
        let len = (0..).take_while(|i| *text.add(*i) != 0).count();
        println!("names: {}", String::from_utf16_lossy(std::slice::from_raw_parts(text, len)));

        let (mut own, mut plain): (HANDLE, HANDLE) = (ptr::null_mut(), ptr::null_mut());
        ok(OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &mut own), "own token");
        ok(CreateRestrictedToken(own, LUA_TOKEN, 0, ptr::null(), 0, ptr::null(), 0, ptr::null(), &mut plain), "plain token");
        ok(ImpersonateLoggedOnUser(plain), "act as a plain person");
        let can = open(READ_CONTROL | WRITE_DAC);
        RevertToSelf();
        println!("names: a person without administrator rights can change them: {:x?}", can.map(|_| "yes"));
        0
    }
}
