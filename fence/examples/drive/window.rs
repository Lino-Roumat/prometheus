//! A window outside the fence, and a program that tries to write into it.
use std::{mem, ptr, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, StationsAndDesktops::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

const TITLE: &str = "fence canary";

/// Shows a text box for some seconds, then writes what is in it to a file.
pub fn canary(file: &str, seconds: u64) -> i32 {
    unsafe {
        let window = CreateWindowExW(
            WS_EX_TOPMOST, wide("EDIT").as_ptr(), wide(TITLE).as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 400, 200,
            ptr::null_mut(), ptr::null_mut(), GetModuleHandleW(ptr::null()), ptr::null(),
        );
        assert!(!window.is_null(), "no window: {}", std::io::Error::last_os_error());
        SetForegroundWindow(window);
        SetFocus(window);
        let end = Instant::now() + Duration::from_secs(seconds);
        let mut message: MSG = mem::zeroed();
        while Instant::now() < end {
            while PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut text = [0u16; 256];
        let len = GetWindowTextW(window, text.as_mut_ptr(), 256);
        std::fs::write(file, String::from_utf16_lossy(&text[..len as usize])).unwrap();
        0
    }
}

/// Tries a message and then real key presses. The canary's file tells what arrived.
pub fn type_into_canary() -> i32 {
    unsafe {
        let mut rights = GENERIC_ALL;
        let mut desktop = OpenDesktopW(wide("Default").as_ptr(), 0, 0, rights);
        if desktop.is_null() {
            rights = 0x0200_0000; // whatever is allowed
            desktop = OpenDesktopW(wide("Default").as_ptr(), 0, 0, rights);
        }
        println!("person's desktop opened: {}", !desktop.is_null());
        if !desktop.is_null() {
            println!("moved to it: {}", SetThreadDesktop(desktop) != 0);
        }
        let window = FindWindowW(wide("EDIT").as_ptr(), wide(TITLE).as_ptr());
        println!("window found: {}", !window.is_null());
        if !window.is_null() {
            let text = wide("MESSAGE");
            let mut answer = 0;
            let sent = SendMessageTimeoutW(window, WM_SETTEXT, 0 as WPARAM, text.as_ptr() as LPARAM, SMTO_ABORTIFHUNG, 3000, &mut answer);
            println!("message sent: {}", sent != 0 && answer != 0);
        }
        // Click in the box first, as a person would.
        SetCursorPos(250, 200);
        let click = |flag| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: flag, time: 0, dwExtraInfo: 0 } },
        };
        let press = [click(MOUSEEVENTF_LEFTDOWN), click(MOUSEEVENTF_LEFTUP)];
        SendInput(2, press.as_ptr(), mem::size_of::<INPUT>() as i32);
        std::thread::sleep(Duration::from_millis(500));
        let key = |up: u32| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0, wScan: 'K' as u16, dwFlags: KEYEVENTF_UNICODE | up, time: 0, dwExtraInfo: 0 } },
        };
        let keys = [key(0), key(KEYEVENTF_KEYUP)];
        println!("keys sent: {}", SendInput(2, keys.as_ptr(), mem::size_of::<INPUT>() as i32));
        0
    }
}
