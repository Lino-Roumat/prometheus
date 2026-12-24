//! Starting programs for a model. In the installed app they run inside the fence, see `fence/`.

use crate::problem::Result;
use std::path::{Path, PathBuf};
use tokio::process::Command;

/// Where a program shows itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Seen {
    /// Nowhere. Only what it writes comes back.
    #[default]
    No,
    /// On the person's desktop, with the windows it makes.
    Window,
    /// There too, in a text window in which the person types.
    Typed,
}

pub struct Program {
    /// One command line, as typed in PowerShell.
    pub line: String,
    /// Where it starts.
    pub folder: PathBuf,
    /// The only place where it may write.
    pub project: PathBuf,
    /// The person allowed it for this one program.
    pub internet: bool,
    pub seen: Seen,
}

pub trait Runner: Send + Sync {
    /// The shell the model writes for, such as "PowerShell on Windows".
    fn shell(&self) -> &'static str;
    /// False until the person turned running programs on. Models are not offered the tool before that.
    fn ready(&self) -> bool {
        true
    }
    /// The command to start. Ending it must end everything it started. May take a while the first time.
    fn command(&self, p: &Program) -> Result<Command>;
    /// The agent no longer works in this project.
    fn forget(&self, _project: &Path) -> Result<()> {
        Ok(())
    }

    /// All programs of an answer have ended.
    fn rest(&self, _project: &Path) -> Result<()> {
        Ok(())
    }
}
