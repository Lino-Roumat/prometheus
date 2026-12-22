//! Programs find each other through names in a list that Windows keeps per session. Rust's compiler makes
//! one, and the narrowed token isn't allowed to. This opens that list for the fence.

use super::api::{other, wide};
use super::rights::{allow, give_open, Rule};
use std::{io, mem, ptr};
use windows_sys::{
    Wdk::{Foundation::OBJECT_ATTRIBUTES, Storage::FileSystem::NtOpenDirectoryObject},
    Win32::{
        Foundation::*,
        Security::Authorization::SE_KERNEL_OBJECT,
        System::{RemoteDesktop::ProcessIdToSessionId, Threading::GetCurrentProcessId, WindowsProgramming::RtlInitUnicodeString},
    },
};

/// Look up, find, make names and make lists.
const USE: u32 = 0xF;
const READ_AND_CHANGE_RIGHTS: u32 = 0x0002_0000 | 0x0004_0000;

pub fn open_to(who: &[&str]) -> io::Result<()> {
    unsafe {
        let mut session = 0;
        ProcessIdToSessionId(GetCurrentProcessId(), &mut session);
        let path = wide(if session == 0 { r"\BaseNamedObjects".into() } else { format!(r"\Sessions\{session}\BaseNamedObjects") });
        let mut name: UNICODE_STRING = mem::zeroed();
        RtlInitUnicodeString(&mut name, path.as_ptr());
        let mut what: OBJECT_ATTRIBUTES = mem::zeroed();
        what.Length = mem::size_of::<OBJECT_ATTRIBUTES>() as u32;
        what.ObjectName = &name;
        let mut list: HANDLE = ptr::null_mut();
        let opened = NtOpenDirectoryObject(&mut list, READ_AND_CHANGE_RIGHTS, &what);
        if opened != 0 {
            return Err(other(format!("open the list of names: {opened:x}")));
        }
        let rules: Vec<Rule> = who.iter().map(|w| allow(w, USE, false)).collect();
        let done = give_open(list, SE_KERNEL_OBJECT, &rules);
        CloseHandle(list);
        done
    }
}
