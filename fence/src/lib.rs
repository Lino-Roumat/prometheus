//! The fence around the programs a model runs. They can write only in the project's folder, reach no
//! internet unless the person allowed it, and never see the person's desktop.
//!
//! - Two Windows accounts with few rights, made once with an administrator's yes: one without internet, one
//!   with it. Windows' own filter keeps the first one off the network (`wall`).
//! - Without internet, a narrowed token: a write must also be allowed for an identifier that only this
//!   project's folder knows (`rights`, `inner`).
//! - With internet, Windows' lowest level of trust: a write is only possible in what is marked for it, and
//!   only this project is, as long as the program runs (`marks`). Windows gives no secure connections to a
//!   narrowed token, so curl, cargo and .NET could download nothing with one.
//! - An invisible desktop of its own, and a job, so that everything ends together (`outer`).
//! - What the person opens to see it is on their own desktop, always at the lowest level of trust. There it can
//!   make windows, but not type into others, listen to the keys or look at the screen (`shown`).
//!
//! What it does not stop: looking up names, pings, and talking to programs on this PC other than the model
//! apps. ARCHITECTURE.md says why.

mod env;
mod key;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::{main, Fence, Order, Passwords, Seen};

/// Changes when an older setup is no longer enough, so that it is made again.
pub const VERSION: u32 = 1;

/// The names of the two accounts. Windows allows 20 letters.
pub const WITHOUT_INTERNET: &str = "PrometheusAgent";
pub const WITH_INTERNET: &str = "PrometheusAgentNet";

/// The group they are both in.
pub const GROUP: &str = "PrometheusPrograms";

/// What the model apps listen on. Programs inside must not use them: they could change or start models.
pub const CLOSED_PORTS: &[u16] = &[47831, 18500, 11434, 1234];
