//! A program the person opened to see it. It makes its windows on their own desktop, where all their other
//! windows are, so it gets only the rights that takes, and only while such a program runs.

use super::api::{ok, other, wide};
use super::rights::{allow, give_open, take_open};
use super::setup;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::Duration;
use std::{fs, io, mem, ptr};
use windows_sys::Win32::{
    Foundation::*,
    Security::Authorization::SE_WINDOW_OBJECT,
    Storage::FileSystem::FILE_SHARE_READ,
    System::{JobObjects::*, StationsAndDesktops::*, Threading::*},
};

/// The person's own, by its full name.
pub const DESKTOP: &str = r"WinSta0\Default";

/// Make windows and menus, and draw in them. Not among them: listening to the keys (0x8, 0x10) or pressing
/// them (0x20).
const RIGHTS: u32 = 0x0002_00C7;
const READ_AND_CHANGE_RIGHTS: u32 = 0x0002_0000 | 0x0004_0000;
const LOOK_AGAIN: Duration = Duration::from_millis(300);

/// Held for as long as the program runs. Its file also tells that the desktop may still be open.
pub struct Held(#[allow(dead_code)] fs::File);

fn sign() -> PathBuf {
    setup::dir().join("homes").join("shown")
}

unsafe fn with_desktop(how: impl FnOnce(HANDLE) -> io::Result<()>) -> io::Result<()> {
    let desktop = OpenDesktopW(wide("Default").as_ptr(), 0, 0, READ_AND_CHANGE_RIGHTS);
    ok(!desktop.is_null() as i32, "find the person's desktop")?;
    let done = how(desktop);
    CloseDesktop(desktop);
    done
}

pub fn open(group: &str) -> io::Result<Held> {
    let held = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(FILE_SHARE_READ | 2).open(sign())?;
    unsafe { with_desktop(|d| give_open(d, SE_WINDOW_OBJECT, &[allow(group, RIGHTS, false)]))? };
    Ok(Held(held))
}

/// Closes the desktop again, unless a program still needs it or it was never opened.
pub fn clear(group: &str) -> io::Result<()> {
    let sign = sign();
    if !sign.exists() {
        return Ok(());
    }
    // nobody else has it open, and nobody else can open it now
    let Ok(alone) = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(&sign) else { return Ok(()) };
    unsafe { with_desktop(|d| take_open(d, SE_WINDOW_OBJECT, &[group]))? };
    drop(alone);
    fs::remove_file(sign)
}

/// A command that opens a window is often over before the window is. This waits until nothing it started runs
/// any more, because everything ends with this process.
pub fn wait_for_the_rest() -> io::Result<()> {
    while unsafe { others()? } {
        std::thread::sleep(LOOK_AGAIN);
    }
    Ok(())
}

/// Whether another program runs in this job. The one that Windows adds for text windows doesn't count.
unsafe fn others() -> io::Result<bool> {
    // the list has a fixed beginning, and room for more numbers than anyone starts programs
    let mut list = vec![0usize; 2 + 1024];
    let size = (list.len() * mem::size_of::<usize>()) as u32;
    let read = QueryInformationJobObject(ptr::null_mut(), JobObjectBasicProcessIdList, list.as_mut_ptr().cast(), size, ptr::null_mut());
    ok(read, "see what still runs")?;
    let found = (*(list.as_ptr() as *const JOBOBJECT_BASIC_PROCESS_ID_LIST)).NumberOfProcessIdsInList as usize;
    let first = mem::offset_of!(JOBOBJECT_BASIC_PROCESS_ID_LIST, ProcessIdList) / mem::size_of::<usize>();
    let all = list.get(first..first + found).ok_or_else(|| other("too many programs"))?;
    Ok(all.iter().any(|id| *id as u32 != GetCurrentProcessId() && !name(*id as u32).ends_with("conhost.exe")))
}

unsafe fn name(process: u32) -> String {
    let open = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
    if open.is_null() {
        // it is just gone, or it is none of ours
        return String::from("conhost.exe");
    }
    let (mut text, mut letters) = ([0u16; 1024], 1024);
    let read = QueryFullProcessImageNameW(open, 0, text.as_mut_ptr(), &mut letters);
    CloseHandle(open);
    if read == 0 { String::new() } else { String::from_utf16_lossy(&text[..letters as usize]).to_lowercase() }
}
