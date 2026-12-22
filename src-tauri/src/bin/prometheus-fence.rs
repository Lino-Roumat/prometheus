//! The small helper that starts the programs of the coding agent, see `fence/`. Installed beside the app.

#![windows_subsystem = "windows"]

fn main() {
    std::process::exit(prometheus_fence::main());
}
