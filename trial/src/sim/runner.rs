//! Runs programs without a fence. Only for tests, which write the programs themselves.

use prometheus_core::agent::runner::{Program, Runner};
use prometheus_core::problem::Result;
use tokio::process::Command;

pub struct Unfenced;

impl Runner for Unfenced {
    fn shell(&self) -> &'static str {
        "a test shell"
    }
    fn command(&self, p: &Program) -> Result<Command> {
        let mut c = if cfg!(windows) { Command::new("powershell") } else { Command::new("sh") };
        c.arg(if cfg!(windows) { "-Command" } else { "-c" }).arg(&p.line).current_dir(&p.folder).env("INTERNET", if p.internet { "yes" } else { "no" });
        Ok(c)
    }
}
