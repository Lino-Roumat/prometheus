//! The repositories of the pretend GitHub: real git ones, in a folder that is gone when the test ends.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use tempfile::TempDir;

pub struct Harbour {
    dir: TempDir,
    works: AtomicUsize,
}

/// Runs git the same way on every computer, whatever its owner set up.
pub fn git(at: &Path, args: &[&str]) -> String {
    let out = command(at, args).output().expect("git is needed for these tests");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn command(at: &Path, args: &[&str]) -> Command {
    let mut c = Command::new("git");
    c.current_dir(at).args(["-c", "core.autocrlf=false", "-c", "protocol.file.allow=always"]).args(args);
    c.env("GIT_CONFIG_GLOBAL", at.join("none")).env("GIT_CONFIG_NOSYSTEM", "1");
    for who in ["AUTHOR", "COMMITTER"] {
        c.env(format!("GIT_{who}_NAME"), "Lino").env(format!("GIT_{who}_EMAIL"), "lino@example.com");
    }
    c
}

impl Default for Harbour {
    fn default() -> Self {
        let h = Harbour { dir: tempfile::tempdir().unwrap(), works: AtomicUsize::new(0) };
        for name in ["lino/boat", "lino/pier"] {
            h.make(name);
        }
        h.push("lino/boat", "main", "Begin", &[("README.md", "# Boat\n\nA small boat.\n"), (".gitignore", "dist/\n"), ("src/old.js", "export const oars = 2\n"), ("src/sail.js", "export const height = 4\nexport const width = 2\n")]);
        h.push("lino/boat", "main", "Add the tests", &[("test/sail.test.js", "// the sail is a rectangle\n")]);
        h.push("lino/boat", "taller-mast", "A taller mast", &[("src/sail.js", "export const height = 9\nexport const width = 2\n")]);
        h
    }
}

impl Harbour {
    pub fn at(&self, repo: &str) -> PathBuf {
        self.dir.path().join(format!("{repo}.git"))
    }

    /// An empty repository.
    pub fn make(&self, repo: &str) {
        let at = self.at(repo);
        fs::create_dir_all(&at).unwrap();
        git(&at, &["init", "-q", "--bare", "-b", "main"]);
    }

    /// Someone sends a change to a branch, which begins at the main one when it is new.
    pub fn push(&self, repo: &str, branch: &str, message: &str, files: &[(&str, &str)]) {
        self.edit(repo, branch, message, |work| {
            for (name, text) in files {
                let file = work.join(name);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, text).unwrap();
            }
        });
    }

    pub fn remove(&self, repo: &str, branch: &str, file: &str) {
        self.edit(repo, branch, "Take it out", |work| fs::remove_file(work.join(file)).unwrap());
    }

    fn edit(&self, repo: &str, branch: &str, message: &str, how: impl Fn(&Path)) {
        let work = self.dir.path().join(format!("work{}", self.works.fetch_add(1, Relaxed)));
        fs::create_dir(&work).unwrap();
        let from = self.at(repo);
        git(&work, &["init", "-q", "-b", "work"]);
        for b in ["main", branch] {
            if self.tip(repo, b).is_some() {
                git(&work, &["fetch", "-q", from.to_str().unwrap(), &format!("refs/heads/{b}")]);
                git(&work, &["reset", "-q", "--hard", "FETCH_HEAD"]);
            }
        }
        how(&work);
        git(&work, &["add", "-A", "-f"]);
        git(&work, &["commit", "-q", "-m", message]);
        git(&work, &["push", "-q", from.to_str().unwrap(), &format!("HEAD:refs/heads/{branch}")]);
    }

    /// Puts a branch into the main one as a single new change, the way most people merge on GitHub.
    pub fn merge(&self, repo: &str, branch: &str, title: &str) {
        let at = self.at(repo);
        let new = git(&at, &["commit-tree", &format!("{branch}^{{tree}}"), "-p", "main", "-m", title]);
        git(&at, &["update-ref", "refs/heads/main", &new]);
        git(&at, &["update-ref", "-d", &format!("refs/heads/{branch}")]);
    }

    pub fn tip(&self, repo: &str, branch: &str) -> Option<String> {
        let out = command(&self.at(repo), &["rev-parse", "-q", "--verify", &format!("refs/heads/{branch}")]).output().unwrap();
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    /// All that ever reached a repository: the names of its branches, and every version of every file and message.
    pub fn everything(&self, repo: &str) -> String {
        let at = self.at(repo);
        let all = git(&at, &["cat-file", "--batch-all-objects", "--batch-check=%(objecttype) %(objectname)"]);
        let words = all.lines().filter_map(|l| l.split_once(' ')).map(|(_, id)| git(&at, &["cat-file", "-p", id]));
        words.chain([git(&at, &["for-each-ref"])]).collect::<Vec<_>>().join("\n")
    }

    /// What a file holds in a branch.
    pub fn read(&self, repo: &str, branch: &str, file: &str) -> Option<String> {
        let out = command(&self.at(repo), &["show", &format!("{branch}:{file}")]).output().unwrap();
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into())
    }

    pub fn files(&self, repo: &str, branch: &str) -> Vec<String> {
        git(&self.at(repo), &["ls-tree", "-r", "--name-only", branch]).lines().map(String::from).collect()
    }

    pub fn log(&self, repo: &str, branch: &str, format: &str) -> Vec<String> {
        git(&self.at(repo), &["log", &format!("--format={format}"), branch]).lines().map(String::from).collect()
    }

    /// One half of git's own conversation over the web.
    pub async fn talk(&self, repo: &str, service: &str, advertise: bool, said: Vec<u8>) -> Vec<u8> {
        let mut args = vec![service, "--stateless-rpc"];
        if advertise {
            args.push("--advertise-refs");
        }
        let mut c = command(&self.at(repo), &args);
        c.arg(".").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let done = tokio::task::spawn_blocking(move || {
            let mut child = c.spawn().unwrap();
            let mut to = child.stdin.take().unwrap();
            let writing = std::thread::spawn(move || drop(std::io::Write::write_all(&mut to, &said)));
            let out = child.wait_with_output().unwrap().stdout;
            writing.join().unwrap();
            out
        });
        done.await.unwrap()
    }
}
