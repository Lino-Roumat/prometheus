//! Trial of the fence around the programs the coding agent runs. See README.md.
#[cfg(windows)]
mod fence;
#[cfg(windows)]
mod names;
#[cfg(windows)]
mod ports;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let code = match args.get(1).map(String::as_str) {
        Some("run") => fence::outer(&args[2..]),
        Some("inner") => fence::inner(&args[2..]),
        Some("canary") => window::canary(&args[2], args[3].parse().unwrap()),
        Some("type") => window::type_into_canary(),
        Some("names") => names::show(),
        Some("close") => ports::close(&args[2], args[3].parse().unwrap()),
        _ => panic!("close | run | inner | canary | type"),
    };
    std::process::exit(code);
}

#[cfg(not(windows))]
fn main() {
    println!("Windows only");
}
