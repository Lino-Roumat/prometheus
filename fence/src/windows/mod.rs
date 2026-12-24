mod accounts;
mod api;
mod check;
mod inner;
mod marks;
mod names;
mod outer;
mod rights;
mod setup;
mod shown;
mod wall;

use crate::{env, key};
use api::{other, plain};
use rights::{allow, give, take, Rule, ALL, DELETE, LOOK, READ, WRITING};
use setup::Ready;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::{fs, io, io::Write as _};

pub use setup::Passwords;

/// The helper program. It is started for each command, and as an administrator to turn the fence on or off.
pub fn main() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["run"] => outer::run(),
        ["inner"] => inner::run(),
        ["check", how, yard] => check::run(how == "online", yard),
        ["setup", ask] => setup::set_up(Path::new(ask)),
        ["remove"] => setup::take_down(),
        _ => 2,
    }
}

/// Where a program shows itself.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Seen {
    /// On a desktop nobody sees.
    #[default]
    No,
    /// On the person's own desktop, with the windows it makes.
    Window,
    /// There too, in a text window in which the person can type.
    Text,
}

/// One command.
pub struct Order<'a> {
    /// As typed in the shell.
    pub line: &'a str,
    pub folder: &'a Path,
    pub project: &'a Path,
    pub internet: bool,
    pub seen: Seen,
}

/// How a program is held. Each way is tried from inside before its first use.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Offline = 0,
    Online = 1,
    /// Without internet, at the lowest level of trust: Windows then keeps it from typing into other windows.
    Shown = 2,
}

fn way(internet: bool, seen: Seen) -> Way {
    if internet { Way::Online } else if seen != Seen::No { Way::Shown } else { Way::Offline }
}

/// Turning on, turning off and using the fence, from Prometheus itself.
pub struct Fence {
    /// The helper that was installed with Prometheus.
    helper: PathBuf,
    /// Whether it was seen to hold since Prometheus started, for each `Way`.
    held: Mutex<[bool; 3]>,
}

impl Fence {
    pub fn new(helper: PathBuf) -> Fence {
        Fence { helper, held: Mutex::default() }
    }

    pub fn is_on(&self) -> bool {
        setup::ready().is_some()
    }

    /// `None` when the person said no to Windows' question. `private` is a folder only they can read.
    pub fn turn_on(&self, private: &Path) -> io::Result<Option<Passwords>> {
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        *held = Default::default();
        let made = setup::turn_on(&self.helper, private)?;
        if let Some(p) = &made {
            self.prove(p, Way::Offline)?;
            held[Way::Offline as usize] = true;
        }
        Ok(made)
    }

    pub fn turn_off(&self) -> io::Result<bool> {
        *self.held.lock().unwrap_or_else(|e| e.into_inner()) = Default::default();
        setup::turn_off(&self.helper)
    }

    /// Makes the project ready and gives the command to start. Its first use may take a while. Ending the
    /// process ends everything it started.
    pub fn command(&self, order: &Order, passwords: &Passwords) -> io::Result<Command> {
        let ready = setup::ready().ok_or_else(|| other("the fence is not turned on"))?;
        {
            let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
            let way = way(order.internet, order.seen);
            if !held[way as usize] {
                self.prove(passwords, way)?;
                held[way as usize] = true;
            }
        }
        let project = plain(order.project);
        let (key, person) = (key::of(&project), api::myself()?);
        let home = make_home(&ready, &key)?;
        open_tools(&ready)?;
        give(&project, &may_change(&ready, &key.sid, &person))?;
        look_through(&ready, &project);
        guard_git(&ready, &project, &key, &person)?;
        // left there when a program with internet, or one the person saw, was stopped
        marks::clear(&key.name, &[&project, &home])?;
        shown::clear(&ready.group)?;
        let line = shell_line(order.line, order.seen)?;
        let mut c = self.order(&line, &plain(order.folder), &project, &home, &key, way(order.internet, order.seen), passwords)?;
        c.env("FENCE_SEEN", format!("{:?}", order.seen));
        Ok(c)
    }

    #[allow(clippy::too_many_arguments)]
    fn order(&self, line: &str, folder: &str, project: &str, home: &str, key: &key::Key, way: Way, passwords: &Passwords) -> io::Result<Command> {
        let internet = way == Way::Online;
        let mut c = Command::new(self.copy()?);
        c.arg("run").current_dir(setup::dir());
        c.env("FENCE_LINE", line).env("FENCE_FOLDER", folder).env("FENCE_HOME", home).env("FENCE_SID", &key.sid);
        c.env("FENCE_KEY", &key.name).env("FENCE_PROJECT", project);
        c.env("FENCE_INTERNET", if internet { "1" } else { "0" }).env("FENCE_LOW", if way == Way::Offline { "0" } else { "1" });
        c.env("FENCE_SEEN", "No").env("FENCE_PARENT", std::process::id().to_string());
        c.env("FENCE_PASSWORD", if internet { &passwords.online } else { &passwords.offline });
        // no black window for the helper
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        Ok(c)
    }

    /// The accounts can't read the person's own folder, where Prometheus is installed.
    fn copy(&self) -> io::Result<PathBuf> {
        let there = setup::dir().join("prometheus-fence.exe");
        let new = fs::read(&self.helper)?;
        if fs::read(&there).ok().as_ref() != Some(&new) {
            fs::write(&there, new)?;
        }
        Ok(there)
    }

    /// Tries to get out, from inside. Nothing else is ever started before this has failed to.
    fn prove(&self, passwords: &Passwords, way: Way) -> io::Result<()> {
        let ready = setup::ready().ok_or_else(|| other("the fence is not turned on"))?;
        let key = key::of("the fence itself");
        let home = make_home(&ready, &key)?;
        let yard = setup::dir().join("yard");
        fs::create_dir_all(&yard)?;
        let yard = plain(&yard);
        give(&yard, &[allow(&ready.group, rights::CHANGE, true)])?;
        let line = format!("\"{}\" check {} \"{yard}\"", self.copy()?.display(), if way == Way::Online { "online" } else { "offline" });
        let out = self.order(&line, &home, &home, &home, &key, way, passwords)?.output()?;
        let said = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if said == check::CLOSED { Ok(()) } else { Err(other(format!("the check failed: {said}"))) }
    }

    /// For when no program runs any more. One with internet, or one the person saw, leaves its marks when it is stopped.
    pub fn rest(&self, project: &Path) -> io::Result<()> {
        if let Some(ready) = setup::ready() {
            shown::clear(&ready.group)?;
        }
        let project = plain(project);
        let key = key::of(&project).name;
        marks::clear(&key, &[&project, &plain(&setup::dir().join("homes").join(&key))])
    }

    /// Takes back what was given for a project the agent no longer works in.
    pub fn forget(&self, project: &Path) -> io::Result<()> {
        let project = plain(project);
        let key = key::of(&project);
        let home = setup::dir().join("homes").join(&key.name);
        let _ = marks::clear(&key.name, &[&project]);
        // a program can make folders that only itself can open; those go when the fence is turned off
        let _ = fs::remove_dir_all(home);
        // without the fence its accounts are gone, and without the project its rights are
        let Some(ready) = setup::ready().filter(|_| Path::new(&project).is_dir()) else { return Ok(()) };
        let all = [ready.group.as_str(), &key.sid];
        for guarded in git_places(&project) {
            take(&guarded.0, &all)?;
        }
        take(&project, &all)
    }

    /// What models are told they write for.
    pub fn shell(&self) -> &'static str {
        if seven().is_some() { "PowerShell 7 on Windows" } else { "Windows PowerShell 5.1, which has no && or ||, so use ;" }
    }
}

/// Rights for a project's own places. The person keeps theirs over what programs make.
fn may_change<'a>(ready: &'a Ready, sid: &'a str, person: &'a str) -> [Rule<'a>; 3] {
    [allow(&ready.group, rights::CHANGE, true), allow(sid, rights::CHANGE, true), allow(person, ALL, true)]
}

/// The project's private folder: settings, caches and temporary files of what runs in it.
fn make_home(ready: &Ready, key: &key::Key) -> io::Result<String> {
    let home = setup::dir().join("homes").join(&key.name);
    for f in env::FOLDERS {
        fs::create_dir_all(home.join(f))?;
    }
    let at = plain(&home);
    give(&at, &may_change(ready, &key.sid, &api::myself()?))?;
    let own = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".gitconfig"));
    let settings = own.and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default();
    // a program can put a link in its place, so it is always made anew
    let file = home.join(".gitconfig");
    let _ = fs::remove_file(&file);
    fs::OpenOptions::new().write(true).create_new(true).open(&file)?.write_all(env::git_settings(&settings).as_bytes())?;
    Ok(at)
}

/// Once in each start of Prometheus: a newly installed tool is seen the next time.
fn open_tools(ready: &Ready) -> io::Result<()> {
    static DONE: OnceLock<()> = OnceLock::new();
    if DONE.get().is_some() {
        return Ok(());
    }
    let person: BTreeMap<String, String> = std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))).collect();
    for folder in env::tool_folders(&person) {
        if Path::new(&folder).is_dir() {
            // one tool that can't be opened is no reason to stop the others
            let _ = give(&folder, &[allow(&ready.group, READ, true)]);
            look_through(ready, &folder);
        }
    }
    let _ = DONE.set(());
    Ok(())
}

/// Some programs, such as Node, look at the name of each folder on the way.
fn look_through(ready: &Ready, folder: &str) {
    let own = std::env::var("USERPROFILE").unwrap_or_default().to_lowercase();
    for above in Path::new(folder).ancestors().skip(1).map(plain) {
        if own.is_empty() || !above.to_lowercase().starts_with(&own) {
            break;
        }
        let _ = give(&above, &[allow(&ready.group, LOOK, false)]);
    }
}

/// Git runs what stands here by itself, later and outside the fence, when the person uses it. The second
/// part says whether what is inside counts too.
fn git_places(project: &str) -> Vec<(String, u32, bool)> {
    let git = format!(r"{project}\.git");
    let all = [(git.clone(), DELETE, false), (format!(r"{git}\hooks"), WRITING, true), (format!(r"{git}\config"), WRITING, false)];
    // a file named .git points elsewhere, and leads out of the project
    if !Path::new(&git).is_dir() {
        return vec![];
    }
    all.into_iter().filter(|(p, _, _)| Path::new(p).exists()).collect()
}

fn guard_git(ready: &Ready, project: &str, key: &key::Key, person: &str) -> io::Result<()> {
    if Path::new(&format!(r"{project}\.git")).is_dir() {
        // so that nobody can make it in our place
        fs::create_dir_all(format!(r"{project}\.git\hooks"))?;
    }
    for (path, rights, inside) in git_places(project) {
        let owner = rights::owner(&path)?;
        if owner == ready.offline || owner == ready.online {
            rights::own(&path, person)?;
        }
        let no = |who| Rule { who, rights, deny: true, inside };
        give(&path, &[no(&ready.group), no(&key.sid)])?;
    }
    Ok(())
}

fn seven() -> Option<PathBuf> {
    std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join(r"PowerShell\7\pwsh.exe")).filter(|p| p.is_file())
}

/// The command line that runs `line` in PowerShell and ends with the exit code of what it ran.
fn shell_line(line: &str, seen: Seen) -> io::Result<String> {
    let old = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let shell = seven().unwrap_or(old);
    // its text window would be gone before anyone could read what went wrong
    let last = if seen == Seen::Text { "if ($code -or -not $fine) { cmd /c pause }\n" } else { "" };
    let whole = format!(
        "$ProgressPreference='SilentlyContinue'\n[Console]::OutputEncoding=New-Object Text.UTF8Encoding $false\n$OutputEncoding=[Console]::OutputEncoding\n$global:LASTEXITCODE=0\n{line}\n$fine=$?\n$code=$LASTEXITCODE\n{last}if ($code) {{ exit $code }}\nif (-not $fine) {{ exit 1 }}\n"
    );
    let coded = base64(&whole.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>());
    // Windows takes no longer command lines
    if coded.len() > 31_000 {
        return Err(other("the command is too long. Write a script file and run that"));
    }
    let quiet = if seen == Seen::Text { "" } else { " -NonInteractive" };
    Ok(format!("\"{}\" -NoLogo -NoProfile{quiet} -ExecutionPolicy Bypass -OutputFormat Text -EncodedCommand {coded}", shell.display()))
}

fn base64(all: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for three in all.chunks(3) {
        let n = three.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - three.len()));
        for k in 0..4 {
            out.push(if k <= three.len() { SIGNS[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    out
}
