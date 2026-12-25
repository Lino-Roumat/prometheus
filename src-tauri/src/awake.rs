//! While an answer is written, this PC doesn't fall asleep. With Max that takes hours, and nobody touches it meanwhile.

use crate::{core, Core};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_SYSTEM_REQUIRED};

/// Windows falls asleep after a minute without anyone at the earliest.
const PAUSE: Duration = Duration::from_secs(25);

pub fn keep(app: AppHandle) {
    std::thread::spawn(move || loop {
        if core(app.state::<Core>().inner()).is_ok_and(|c| c.works()) {
            // begins the time until it falls asleep again, as a key would
            unsafe { SetThreadExecutionState(ES_SYSTEM_REQUIRED) };
        }
        std::thread::sleep(PAUSE);
    });
}
