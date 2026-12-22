//! The two Windows accounts, and the group they are in. Making and removing them needs an administrator.

use super::api::{ok, other, sid_text, text, wide, zero, Sid};
use std::{io, mem, ptr};
use windows_sys::Win32::{
    NetworkManagement::NetManagement::*,
    Security::{Cryptography::*, *},
    System::Registry::*,
    UI::Shell::DeleteProfileW,
};

/// Accounts named here are not shown where people sign in to Windows.
const HIDDEN: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList";
const USERS: &str = "S-1-5-32-545";
const ALREADY_IN: u32 = 1378;
const ALREADY_THERE: [u32; 2] = [1379, 2223];
const NO_SUCH_GROUP: [u32; 2] = [1376, 2220];
const NO_SUCH_USER: u32 = 2221;

/// Long, and with every kind of sign that Windows may ask for.
pub fn password() -> io::Result<String> {
    let mut random = [0u8; 24];
    let made = unsafe { BCryptGenRandom(ptr::null_mut(), random.as_mut_ptr(), random.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if made != 0 {
        return Err(other("no random numbers"));
    }
    Ok(random.iter().fold(String::from("Aa1!"), |all, b| all + &format!("{b:02x}")))
}

/// The identifier of an account or a group, or `None` when there is none.
pub fn find(name: &str) -> Option<String> {
    unsafe {
        let (mut sid, mut size, mut domain, mut letters, mut kind) = ([0u64; 16], 128u32, [0u16; 256], 256u32, 0);
        let found = LookupAccountNameW(ptr::null(), wide(name).as_ptr(), sid.as_mut_ptr().cast(), &mut size, domain.as_mut_ptr(), &mut letters, &mut kind);
        if found == 0 || (kind != SidTypeUser && kind != SidTypeAlias) {
            return None;
        }
        sid_text(sid.as_mut_ptr().cast()).ok()
    }
}

/// Makes the account, or gives it a new password. Returns its identifier.
pub fn make(name: &str, about: &str, password: &str) -> io::Result<String> {
    let (user, about, secret) = (wide(name), wide(about), wide(password));
    unsafe {
        if find(name).is_some() {
            let new = USER_INFO_1003 { usri1003_password: secret.as_ptr() as *mut u16 };
            zero(NetUserSetInfo(ptr::null(), user.as_ptr(), 1003, (&new as *const USER_INFO_1003).cast(), ptr::null_mut()), "renew the account")?;
        } else {
            let mut new: USER_INFO_1 = mem::zeroed();
            new.usri1_name = user.as_ptr() as *mut u16;
            new.usri1_password = secret.as_ptr() as *mut u16;
            new.usri1_comment = about.as_ptr() as *mut u16;
            new.usri1_priv = USER_PRIV_USER;
            new.usri1_flags = UF_SCRIPT | UF_NORMAL_ACCOUNT | UF_DONT_EXPIRE_PASSWD | UF_PASSWD_CANT_CHANGE;
            zero(NetUserAdd(ptr::null(), 1, (&new as *const USER_INFO_1).cast(), ptr::null_mut()), "make the account")?;
        }
        let sid = find(name).ok_or_else(|| other("the new account can't be found"))?;
        put_in(&users()?, &sid)?;
        hide(name)?;
        Ok(sid)
    }
}

/// Makes the group of our accounts. Rights are given to it and never to an account itself, because an
/// account can do more with what is its own, see `inner`.
pub fn make_group(name: &str, about: &str, members: &[&str]) -> io::Result<String> {
    let (group, about) = (wide(name), wide(about));
    let new = LOCALGROUP_INFO_1 { lgrpi1_name: group.as_ptr() as *mut u16, lgrpi1_comment: about.as_ptr() as *mut u16 };
    let made = unsafe { NetLocalGroupAdd(ptr::null(), 1, (&new as *const LOCALGROUP_INFO_1).cast(), ptr::null_mut()) };
    if !ALREADY_THERE.contains(&made) {
        zero(made, "make the group")?;
    }
    members.iter().try_for_each(|m| put_in(name, m))?;
    find(name).ok_or_else(|| other("the new group can't be found"))
}

fn put_in(group: &str, sid: &str) -> io::Result<()> {
    let member = Sid::read(sid)?;
    let info = LOCALGROUP_MEMBERS_INFO_0 { lgrmi0_sid: member.0 };
    let added = unsafe { NetLocalGroupAddMembers(ptr::null(), wide(group).as_ptr(), 0, (&info as *const LOCALGROUP_MEMBERS_INFO_0).cast(), 1) };
    if added == ALREADY_IN { Ok(()) } else { zero(added, "add the account to its group") }
}

pub fn remove_group(name: &str) -> io::Result<()> {
    let gone = unsafe { NetLocalGroupDel(ptr::null(), wide(name).as_ptr()) };
    if NO_SUCH_GROUP.contains(&gone) { Ok(()) } else { zero(gone, "remove the group") }
}

/// "Users" has another name in each language of Windows.
fn users() -> io::Result<String> {
    let sid = Sid::read(USERS)?;
    let (mut name, mut letters, mut domain, mut more, mut kind) = ([0u16; 256], 256u32, [0u16; 256], 256u32, 0);
    unsafe {
        ok(LookupAccountSidW(ptr::null(), sid.0, name.as_mut_ptr(), &mut letters, domain.as_mut_ptr(), &mut more, &mut kind), "find the ordinary users")?;
        Ok(text(name.as_ptr()))
    }
}

fn hide(name: &str) -> io::Result<()> {
    let no = 0u32;
    let set = unsafe { RegSetKeyValueW(HKEY_LOCAL_MACHINE, wide(HIDDEN).as_ptr(), wide(name).as_ptr(), REG_DWORD, (&no as *const u32).cast(), 4) };
    zero(set, "hide the account from the sign-in screen")
}

/// Removes the account and its files.
pub fn remove(name: &str) -> io::Result<()> {
    unsafe {
        if let Some(sid) = find(name) {
            // it has none when no program was ever run
            DeleteProfileW(wide(&sid).as_ptr(), ptr::null(), ptr::null());
        }
        RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, wide(HIDDEN).as_ptr(), wide(name).as_ptr());
        match NetUserDel(ptr::null(), wide(name).as_ptr()) {
            NO_SUCH_USER => Ok(()),
            r => zero(r, "remove the account"),
        }
    }
}
