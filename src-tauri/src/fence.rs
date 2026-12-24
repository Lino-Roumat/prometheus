//! The fence, as the core and the screen know it.

use prometheus_core::agent::runner::{Program, Runner, Seen};
use prometheus_core::problem::{Problem, Result};
use prometheus_core::secrets::Secrets;
use prometheus_fence::{Fence, Order, Passwords};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::process::Command;
use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};

/// Where the passwords of its accounts are, in the Windows password store.
const KEY: &str = "fence";

pub struct Fenced {
    fence: Fence,
    keys: Arc<dyn Secrets>,
    /// A folder of the person's own.
    private: PathBuf,
}

fn broken(e: std::io::Error) -> Problem {
    Problem::new("fence").detail(e.to_string())
}

impl Fenced {
    pub fn new(keys: Arc<dyn Secrets>, private: PathBuf) -> Fenced {
        let helper = std::env::current_exe().unwrap_or_default().with_file_name("prometheus-fence.exe");
        Fenced { fence: Fence::new(helper), keys, private }
    }

    fn passwords(&self) -> Result<Option<Passwords>> {
        Ok(self.keys.get(KEY)?.and_then(|k| serde_json::from_str(&k).ok()))
    }

    /// Whether it is on afterwards. Windows asks for an administrator, and the person can say no.
    pub fn turn(&self, on: bool) -> Result<bool> {
        if on {
            if let Some(p) = self.fence.turn_on(&self.private).map_err(broken)? {
                self.keys.set(KEY, &serde_json::to_string(&p)?)?;
            }
        } else if self.fence.turn_off().map_err(broken)? {
            self.keys.remove(KEY)?;
        }
        Ok(self.ready())
    }
}

impl Runner for Fenced {
    fn shell(&self) -> &'static str {
        self.fence.shell()
    }
    fn ready(&self) -> bool {
        self.fence.is_on() && self.passwords().is_ok_and(|p| p.is_some())
    }
    fn command(&self, p: &Program) -> Result<Command> {
        let passwords = self.passwords()?.ok_or_else(|| Problem::new("fence"))?;
        let seen = match p.seen {
            Seen::No => prometheus_fence::Seen::No,
            Seen::Window => prometheus_fence::Seen::Window,
            Seen::Typed => prometheus_fence::Seen::Text,
        };
        if p.seen != Seen::No {
            // the person just pressed Play here, and Windows would keep a new window behind this one
            unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        }
        let order = Order { line: &p.line, folder: &p.folder, project: &p.project, internet: p.internet, seen };
        Ok(Command::from(self.fence.command(&order, &passwords).map_err(broken)?))
    }
    fn rest(&self, project: &Path) -> Result<()> {
        self.fence.rest(project).map_err(broken)
    }
    fn forget(&self, project: &Path) -> Result<()> {
        self.fence.forget(project).map_err(broken)
    }
}
