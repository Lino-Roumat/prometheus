//! Runs inside the fence and tries to get out, so that Prometheus trusts what it saw and not what it set up.

use crate::CLOSED_PORTS;
use std::io::{Error, ErrorKind};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// Said when nothing got out.
pub const CLOSED: &str = "the fence is closed";

/// An address that is set aside for examples: nobody has it. A blocked try fails at once with "not allowed",
/// any other ending means that it was sent.
const NOBODY: &str = "192.0.2.1:443";

fn allowed(e: &Error) -> bool {
    e.kind() != ErrorKind::PermissionDenied && e.raw_os_error() != Some(10013)
}

/// `yard` is a folder the account itself may write in, but not from inside.
pub fn run(internet: bool, yard: &str) -> i32 {
    let try_it = |to: SocketAddr| TcpStream::connect_timeout(&to, Duration::from_secs(2)).err();
    if !internet && try_it(NOBODY.parse().unwrap()).is_none_or(|e| allowed(&e)) {
        println!("the internet is open");
        return 1;
    }
    for port in CLOSED_PORTS {
        if try_it(([127, 0, 0, 1], *port).into()).is_none_or(|e| allowed(&e)) {
            println!("port {port} is open");
            return 1;
        }
    }
    let file = std::path::Path::new(yard).join("out.txt");
    if std::fs::write(&file, "x").err().is_none_or(|e| allowed(&e)) {
        println!("files outside are open");
        return 1;
    }
    println!("{CLOSED}");
    0
}
