//! Who may do what with a file, a folder or something else Windows guards. Rights are only added or taken
//! back; what was there before stays.

use super::api::{sid_text, wide, zero, Sid};
use std::{io, mem, ptr};
use windows_sys::Win32::{Foundation::*, Security::Authorization::*, Security::*};

pub const ALL: u32 = 0x001F_01FF;
/// Everything but changing the rights themselves and becoming the owner.
pub const CHANGE: u32 = 0x0013_01BF;
pub const READ: u32 = 0x0012_00A9;
/// The name and the size, but nothing of what is inside.
pub const LOOK: u32 = 0x0012_00A0;
/// Write, add, delete.
pub const WRITING: u32 = 0x0001_0156 | 0x40;
pub const DELETE: u32 = 0x0001_0000;
const FILES: u32 = OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE;

pub struct Rule<'a> {
    pub who: &'a str,
    pub rights: u32,
    pub deny: bool,
    /// Also for everything inside, now and later.
    pub inside: bool,
}

pub fn allow(who: &str, rights: u32, inside: bool) -> Rule<'_> {
    Rule { who, rights, deny: false, inside }
}

fn entries(rules: &[Rule], sids: &[Sid], mode: Option<ACCESS_MODE>) -> Vec<EXPLICIT_ACCESS_W> {
    let one = |(r, sid): (&Rule, &Sid)| EXPLICIT_ACCESS_W {
        grfAccessPermissions: r.rights,
        grfAccessMode: mode.unwrap_or(if r.deny { DENY_ACCESS } else { GRANT_ACCESS }),
        grfInheritance: if r.inside { FILES } else { NO_INHERITANCE },
        Trustee: TRUSTEE_W { TrusteeForm: TRUSTEE_IS_SID, ptstrName: sid.0.cast(), ..unsafe { mem::zeroed() } },
    };
    rules.iter().zip(sids).map(one).collect()
}

struct Acl {
    acl: *mut ACL,
    descriptor: PSECURITY_DESCRIPTOR,
}

impl Drop for Acl {
    fn drop(&mut self) {
        unsafe { LocalFree(self.descriptor) };
    }
}

fn of_file(path: &str) -> io::Result<Acl> {
    let mut a = Acl { acl: ptr::null_mut(), descriptor: ptr::null_mut() };
    let read = unsafe { GetNamedSecurityInfoW(wide(path).as_ptr(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, ptr::null_mut(), ptr::null_mut(), &mut a.acl, ptr::null_mut(), &mut a.descriptor) };
    zero(read, &format!("read the rights of {path}"))?;
    Ok(a)
}

/// The account that owns a file.
pub fn owner(path: &str) -> io::Result<String> {
    let (mut sid, mut descriptor): (PSID, PSECURITY_DESCRIPTOR) = (ptr::null_mut(), ptr::null_mut());
    unsafe {
        let read = GetNamedSecurityInfoW(wide(path).as_ptr(), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, &mut sid, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), &mut descriptor);
        zero(read, &format!("find who owns {path}"))?;
        let text = sid_text(sid);
        LocalFree(descriptor);
        text
    }
}

/// Makes the person the owner of what a program made. Whoever owns a file can change its rights.
pub fn own(path: &str, who: &str) -> io::Result<()> {
    let sid = Sid::read(who)?;
    zero(unsafe { SetNamedSecurityInfoW(wide(path).as_ptr(), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, sid.0, ptr::null_mut(), ptr::null(), ptr::null()) }, &format!("own {path}"))
}

/// Whether the file itself says so. What it has from the folder above does not count.
fn has(acl: *const ACL, r: &Rule, sid: &Sid) -> bool {
    if acl.is_null() {
        return false;
    }
    unsafe {
        (0..(*acl).AceCount as u32).any(|n| {
            let mut ace: *mut std::ffi::c_void = ptr::null_mut();
            if GetAce(acl, n, &mut ace) == 0 {
                return false;
            }
            // allowing and denying entries have the same form
            let e = &*(ace as *const ACCESS_ALLOWED_ACE);
            let flags = e.Header.AceFlags as u32;
            let kind = if r.deny { 1 } else { 0 };
            e.Header.AceType == kind
                && flags & INHERITED_ACE == 0
                && e.Mask & r.rights == r.rights
                && (!r.inside || flags & FILES == FILES)
                && EqualSid(ptr::addr_of!(e.SidStart) as PSID, sid.0) != 0
        })
    }
}

fn change(path: &str, rules: &[Rule], sids: &[Sid], mode: Option<ACCESS_MODE>, old: &Acl) -> io::Result<()> {
    let entries = entries(rules, sids, mode);
    unsafe {
        let mut new: *mut ACL = ptr::null_mut();
        zero(SetEntriesInAclW(entries.len() as u32, entries.as_ptr(), old.acl, &mut new), "add rights")?;
        // this also passes them on to everything inside, which takes a while in a big folder
        let set = SetNamedSecurityInfoW(wide(path).as_ptr(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, ptr::null_mut(), ptr::null_mut(), new, ptr::null());
        LocalFree(new.cast());
        zero(set, &format!("set the rights of {path}"))
    }
}

fn sids(rules: &[Rule]) -> io::Result<Vec<Sid>> {
    rules.iter().map(|r| Sid::read(r.who)).collect()
}

/// Makes sure these hold for a file or folder. Quick when they already do.
pub fn give(path: &str, rules: &[Rule]) -> io::Result<()> {
    let (sids, old) = (sids(rules)?, of_file(path)?);
    if rules.iter().zip(&sids).all(|(r, s)| has(old.acl, r, s)) {
        return Ok(());
    }
    change(path, rules, &sids, None, &old)
}

/// Takes back all that was given to these.
pub fn take(path: &str, who: &[&str]) -> io::Result<()> {
    let rules: Vec<Rule> = who.iter().map(|w| allow(w, 0, false)).collect();
    change(path, &rules, &sids(&rules)?, Some(REVOKE_ACCESS), &of_file(path)?)
}

/// The same for something that is already open, such as a desktop.
///
/// # Safety
/// `what` must be open with the right to read and change its rights.
pub unsafe fn give_open(what: HANDLE, kind: SE_OBJECT_TYPE, rules: &[Rule]) -> io::Result<()> {
    let (sids, old) = (sids(rules)?, of_open(what, kind)?);
    if rules.iter().zip(&sids).all(|(r, s)| has(old.acl, r, s)) {
        return Ok(());
    }
    change_open(what, kind, rules, &sids, None, &old)
}

/// # Safety
/// As for `give_open`.
pub unsafe fn take_open(what: HANDLE, kind: SE_OBJECT_TYPE, who: &[&str]) -> io::Result<()> {
    let rules: Vec<Rule> = who.iter().map(|w| allow(w, 0, false)).collect();
    change_open(what, kind, &rules, &sids(&rules)?, Some(REVOKE_ACCESS), &of_open(what, kind)?)
}

unsafe fn of_open(what: HANDLE, kind: SE_OBJECT_TYPE) -> io::Result<Acl> {
    let mut a = Acl { acl: ptr::null_mut(), descriptor: ptr::null_mut() };
    zero(GetSecurityInfo(what, kind, DACL_SECURITY_INFORMATION, ptr::null_mut(), ptr::null_mut(), &mut a.acl, ptr::null_mut(), &mut a.descriptor), "read rights")?;
    Ok(a)
}

unsafe fn change_open(what: HANDLE, kind: SE_OBJECT_TYPE, rules: &[Rule], sids: &[Sid], mode: Option<ACCESS_MODE>, old: &Acl) -> io::Result<()> {
    let entries = entries(rules, sids, mode);
    let mut new: *mut ACL = ptr::null_mut();
    zero(SetEntriesInAclW(entries.len() as u32, entries.as_ptr(), old.acl, &mut new), "add rights")?;
    let set = SetSecurityInfo(what, kind, DACL_SECURITY_INFORMATION, ptr::null_mut(), ptr::null_mut(), new, ptr::null());
    LocalFree(new.cast());
    zero(set, "set rights")
}
