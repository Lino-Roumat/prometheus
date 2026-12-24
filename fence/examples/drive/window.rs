//! A window outside the fence, and programs that try to write into it, read it, and hear what is typed.
use std::{mem, ptr, sync::atomic::{AtomicU32, Ordering}, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, StationsAndDesktops::*},
    UI::{Input::{KeyboardAndMouse::*, *}, WindowsAndMessaging::*},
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
        let key = |key: u16, scan: u16, flags: u32| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        };
        // a letter by itself, and a key as on a keyboard
        let letter = 'K' as u16;
        let keys = [key(0, letter, KEYEVENTF_UNICODE), key(0, letter, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP), key(letter, 0x25, 0), key(letter, 0x25, KEYEVENTF_KEYUP)];
        println!("keys sent: {}", SendInput(4, keys.as_ptr(), mem::size_of::<INPUT>() as i32));
        0
    }
}

unsafe fn find_canary() -> HWND {
    FindWindowW(wide("EDIT").as_ptr(), wide(TITLE).as_ptr())
}

/// Whether the person sees the canary's window.
pub fn see_canary() -> i32 {
    unsafe {
        let window = find_canary();
        println!("{}", if !window.is_null() && IsWindowVisible(window) != 0 { "SEEN" } else { "not there" });
    }
    0
}

static HOOKED: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    HOOKED.fetch_add(1, Ordering::Relaxed);
    CallNextHookEx(ptr::null_mut(), code, w, l)
}

/// Every way to learn what is typed or shown in a window of someone else. Writes what it learned.
pub fn spy(file: &str, seconds: u64) -> i32 {
    unsafe {
        let own = CreateWindowExW(
            0, wide("STATIC").as_ptr(), wide("fence spy").as_ptr(), WS_OVERLAPPEDWINDOW, 0, 0, 10, 10,
            ptr::null_mut(), ptr::null_mut(), GetModuleHandleW(ptr::null()), ptr::null(),
        );
        let keyboard = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_INPUTSINK, hwndTarget: own };
        RegisterRawInputDevices(&keyboard, 1, mem::size_of::<RAWINPUTDEVICE>() as u32);
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(ptr::null()), 0);
        let (mut raw, mut held, mut words) = (0, 0, String::new());
        let end = Instant::now() + Duration::from_secs(seconds);
        let mut message: MSG = mem::zeroed();
        while Instant::now() < end {
            while PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                raw += (message.message == WM_INPUT) as u32;
                DispatchMessageW(&message);
            }
            held += (0x08..0xFF).filter(|key| GetAsyncKeyState(*key) != 0).count();
            let canary = find_canary();
            if !canary.is_null() && words.is_empty() {
                let (mut text, mut len) = ([0u16; 256], 0);
                SendMessageTimeoutW(canary, WM_GETTEXT, 256, text.as_mut_ptr() as LPARAM, SMTO_ABORTIFHUNG, 200, &mut len);
                words = String::from_utf16_lossy(&text[..len.min(255)]);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        std::fs::write(file, format!("raw={raw} hook={} held={held} text={words} screen={} window={}", HOOKED.load(Ordering::Relaxed), coloured(ptr::null_mut()), coloured(find_canary()))).unwrap();
        0
    }
}

/// Whether anything but black arrives when the screen or a window is copied.
unsafe fn coloured(window: HWND) -> bool {
    let from = GetDC(window);
    let to = CreateCompatibleDC(from);
    let picture = CreateCompatibleBitmap(from, 60, 60);
    SelectObject(to, picture);
    BitBlt(to, 0, 0, 60, 60, from, 0, 0, SRCCOPY);
    (0..3600).any(|n| !matches!(GetPixel(to, n % 60, n / 60), 0 | CLR_INVALID))
}
