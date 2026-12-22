//! Starting programs for a model. On Windows they run inside the fence, see `fence`.

use crate::problem::Result;
use std::path::PathBuf;
use tokio::process::Command;

pub struct Program {
    /// One command line, as typed in PowerShell.
    pub line: String,
    /// Where it starts.
    pub folder: PathBuf,
    /// The only place where it may write.
    pub project: PathBuf,
    /// The person allowed it for this one program.
    pub internet: bool,
}

pub trait Runner: Send + Sync {
    /// The shell the model writes for, such as "PowerShell on Windows".
    fn shell(&self) -> &'static str;
    /// The command to start. Ending it must end everything it started.
    fn command(&self, p: &Program) -> Result<Command>;
}
