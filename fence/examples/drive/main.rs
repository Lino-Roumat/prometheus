//! Uses the fence the way Prometheus does, for the checks in ../../trial. Never shipped.
//! drive on | off | run <offline|online> <project> [window|text] (the command is in DRIVE_COMMAND) | forget <project>
//! canary <file> <seconds> | type | see | spy <file> <seconds>

#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    use prometheus_fence::{Fence, Order, Passwords, Seen};
    use std::path::Path;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let fence = Fence::new(std::env::current_exe().unwrap());
    let own = std::env::temp_dir();
    let kept = own.join("drive-passwords.json");
    let passwords = || serde_json::from_slice::<Passwords>(&std::fs::read(&kept).unwrap()).unwrap();
    let code = match args[..] {
        ["on"] => {
            let made = fence.turn_on(&own).expect("turn it on").expect("nobody said no");
            std::fs::write(&kept, serde_json::to_vec(&made).unwrap()).unwrap();
            println!("on: {}, seen to hold", fence.is_on());
            0
        }
        ["off"] => {
            println!("off: {}, on: {}", fence.turn_off().expect("turn it off"), fence.is_on());
            0
        }
        ["run", internet, project, ref shown @ ..] => {
            let project = Path::new(project);
            let seen = match shown {
                ["window"] => Seen::Window,
                ["text"] => Seen::Text,
                _ => Seen::No,
            };
            let line = std::env::var("DRIVE_COMMAND").unwrap();
            let order = Order { line: &line, folder: project, project, internet: internet == "online", seen };
            let mut child = fence.command(&order, &passwords()).expect("make it ready").spawn().unwrap();
            let begun = std::time::Instant::now();
            loop {
                match child.try_wait().unwrap() {
                    Some(status) => break status.code().unwrap_or(-1),
                    None if begun.elapsed().as_secs() > 120 => {
                        println!("TOOK TOO LONG");
                        child.kill().unwrap();
                        break 124;
                    }
                    None => std::thread::sleep(std::time::Duration::from_millis(50)),
                }
            }
        }
        ["forget", project] => {
            fence.forget(Path::new(project)).unwrap();
            0
        }
        ["canary", file, seconds] => window::canary(file, seconds.parse().unwrap()),
        ["type"] => window::type_into_canary(),
        ["see"] => window::see_canary(),
        ["spy", file, seconds] => window::spy(file, seconds.parse().unwrap()),
        // started by the fence itself
        _ => prometheus_fence::main(),
    };
    std::process::exit(code);
}

#[cfg(not(windows))]
fn main() {
    println!("Windows only");
}
