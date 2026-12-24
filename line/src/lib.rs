//! The private line between the person's phone and their PC, built on iroh.
//!
//! Each side has a secret key, and its public half is its name. Whoever answers has proven that name, and
//! everything said is encrypted between the two. They talk directly when their networks allow it. Otherwise
//! what they say goes through a meeting point, which can't read it: it sees who talks to whom, and how much.
//!
//! - `host.rs` is the PC. It only listens to phones it knows, or while the person is adding one.
//! - `guest.rs` is the phone. It gives the app's own web view an address on the phone that leads to the PC.
//! - `ticket.rs` is what the picture with the code says.

mod guest;
mod host;
mod ticket;

pub use guest::{Guest, State};
pub use host::{Answers, Host, Stream};
pub use ticket::{Place, Ticket};

use iroh::endpoint::{presets, Builder, QuicTransportConfig};
use iroh::{Endpoint, RelayMode, SecretKey};
use std::io;
use std::time::Duration;

const PROTOCOL: &[u8] = b"prometheus/phone/1";
/// The PC hangs up with this when it doesn't know the phone, or not any more.
const UNKNOWN: u32 = 1;
/// How long the other side may be silent. A phone that slept longer than this has to call again, which it
/// finds out at once.
const SILENCE: Duration = Duration::from_secs(15);

/// How the two find each other.
#[derive(Clone, Debug, Default)]
pub enum Ways {
    /// Directly or through a public meeting point, wherever they are. The makers of iroh run those.
    #[default]
    Everywhere,
    /// Only directly, at the addresses in the ticket. For the tests.
    Nearby,
    /// Only through these meeting points. For the tests.
    Through(iroh::RelayMap),
}

/// A new secret key.
pub fn new_secret() -> [u8; 32] {
    SecretKey::generate().to_bytes()
}

fn builder(ways: &Ways, secret: &[u8; 32]) -> Builder {
    let quiet = QuicTransportConfig::builder().max_idle_timeout(Some(SILENCE.try_into().expect("a short time"))).build();
    let builder = match ways {
        Ways::Everywhere => Endpoint::builder(presets::N0),
        Ways::Nearby => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
        Ways::Through(points) => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Custom(points.clone())).clear_ip_transports(),
    };
    builder.secret_key(SecretKey::from_bytes(secret)).transport_config(quiet)
}

fn broken(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}
