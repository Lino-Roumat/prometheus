use super::*;
use tempfile::TempDir;

struct Trial {
    _folder: TempDir,
    project: PathBuf,
    undo: Undo,
}

impl Trial {
    fn new(files: &[(&str, &str)]) -> Trial {
        let folder = tempfile::tempdir().unwrap();
        let project = folder.path().join("project");
        fs::create_dir(&project).unwrap();
        let t = Trial { undo: Undo::new(folder.path().join("undo")), project, _folder: folder };
        files.iter().for_each(|(p, text)| t.write(p, text));
        t
    }
    fn write(&self, path: &str, text: &str) {
        let full = self.project.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.project.join(path)).ok()
    }
    fn remove(&self, path: &str) {
        fs::remove_file(self.project.join(path)).unwrap();
    }
    fn begin(&self) -> String {
        self.undo.begin(&self.project).unwrap().task
    }
    /// Everything in the project, by path. Folders end with a slash.
    fn all(&self) -> BTreeMap<String, Vec<u8>> {
        fn look(at: &Path, name: &str, all: &mut BTreeMap<String, Vec<u8>>) {
            for e in fs::read_dir(at).unwrap().flatten() {
                let path = format!("{name}{}", e.file_name().to_string_lossy());
                if e.file_type().unwrap().is_dir() {
                    all.insert(format!("{path}/"), vec![]);
                    look(&e.path(), &format!("{path}/"), all);
                } else {
                    all.insert(path, fs::read(e.path()).unwrap());
                }
            }
        }
        let mut all = BTreeMap::new();
        look(&self.project, "", &mut all);
        all
    }
}

fn clean() -> Outcome {
    Outcome::Done(Report::default())
}

fn change(kind: Kind, path: &str) -> Change {
    Change { kind, path: path.into() }
}

#[test]
fn a_task_is_undone_and_brought_back() {
    let t = Trial::new(&[("water.glsl", "old"), ("old/test.glsl", "test"), ("same.txt", "same")]);
    let before = t.all();
    let task = t.begin();
    t.write("water.glsl", "new");
    t.write("textures/deep/ripples.png", "picture");
    t.remove("old/test.glsl");
    fs::remove_dir(t.project.join("old")).unwrap();
    let after = t.all();
    let s = t.undo.finish(&task).unwrap();
    assert_eq!(s.changes, [change(Kind::Deleted, "old/test.glsl"), change(Kind::New, "textures/deep/ripples.png"), change(Kind::Changed, "water.glsl")]);

    for _ in 0..2 {
        assert_eq!(t.undo.undo(&task, Edited::Ask).unwrap(), clean());
        assert_eq!(t.all(), before);
        assert_eq!(t.undo.undo(&task, Edited::Ask).unwrap_err().code, "cannot_undo");
        assert_eq!(t.undo.bring_back(&task, Edited::Ask).unwrap(), clean());
        assert_eq!(t.all(), after);
    }
}

#[test]
fn files_the_person_changed_since_are_asked_about_first() {
    let t = Trial::new(&[("a.txt", "a"), ("b.txt", "b")]);
    let task = t.begin();
    t.write("a.txt", "a by the agent");
    t.write("b.txt", "b by the agent");
    t.undo.finish(&task).unwrap();
    t.write("a.txt", "a by me");
    t.write("mine.txt", "mine");
    let asks = Outcome::Asks { edited: vec!["a.txt".into()] };
    assert_eq!(t.undo.undo(&task, Edited::Ask).unwrap(), asks);
    assert_eq!((t.read("a.txt").unwrap(), t.read("b.txt").unwrap()), ("a by me".into(), "b by the agent".into()));

    let kept = Outcome::Done(Report { kept: vec!["a.txt".into()], failed: vec![] });
    assert_eq!(t.undo.undo(&task, Edited::Keep).unwrap(), kept);
    assert_eq!((t.read("a.txt").unwrap(), t.read("b.txt").unwrap(), t.read("mine.txt").unwrap()), ("a by me".into(), "b".into(), "mine".into()));
    assert_eq!(t.undo.bring_back(&task, Edited::Ask).unwrap(), clean());
    assert_eq!(t.read("b.txt").unwrap(), "b by the agent");

    // replaced, and still not lost
    assert_eq!(t.undo.undo(&task, Edited::Replace).unwrap(), clean());
    assert_eq!(t.read("a.txt").unwrap(), "a");
    assert_eq!(t.undo.bring_back(&task, Edited::Ask).unwrap(), clean());
    assert_eq!(t.read("a.txt").unwrap(), "a by me");
}

#[test]
fn an_older_task_can_be_undone_without_losing_a_newer_one() {
    let t = Trial::new(&[("a", "1"), ("b", "1")]);
    let first = t.begin();
    t.write("a", "2");
    t.write("b", "2");
    t.undo.finish(&first).unwrap();
    let second = t.begin();
    t.write("b", "3");
    t.undo.finish(&second).unwrap();
    assert_eq!(t.undo.undo(&first, Edited::Ask).unwrap(), Outcome::Asks { edited: vec!["b".into()] });
    t.undo.undo(&first, Edited::Keep).unwrap();
    assert_eq!((t.read("a").unwrap(), t.read("b").unwrap()), ("1".into(), "3".into()));
}

#[test]
fn a_change_that_hides_its_time_is_still_seen() {
    let t = Trial::new(&[("a.txt", "one")]);
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(1000);
    let set_back = || fs::File::options().write(true).open(t.project.join("a.txt")).unwrap().set_modified(old).unwrap();
    set_back();
    t.undo.finish(&t.begin()).unwrap();
    let task = t.begin();
    t.write("a.txt", "two");
    set_back();
    assert_eq!(t.undo.finish(&task).unwrap().changes, [change(Kind::Changed, "a.txt")]);
    t.undo.undo(&task, Edited::Ask).unwrap();
    assert_eq!(t.read("a.txt").unwrap(), "one");
}

#[test]
fn tools_folders_are_left_alone_but_not_ones_that_only_share_a_name() {
    let t = Trial::new(&[("package.json", "{}"), ("node_modules/x/i.js", "x"), ("sub/target/goal.txt", "mine")]);
    let task = t.begin();
    t.write("node_modules/x/i.js", "changed");
    t.write("sub/target/goal.txt", "changed");
    // makes "target" a tool's folder from now on, with files of the person in it
    t.write("sub/Cargo.toml", "");
    let s = t.undo.finish(&task).unwrap();
    assert_eq!(s.changes, [change(Kind::New, "sub/Cargo.toml")]);
    assert_eq!(s.left_out.keys().collect::<Vec<_>>(), ["node_modules", "sub/target"]);
    t.undo.undo(&task, Edited::Ask).unwrap();
    assert_eq!(t.read("node_modules/x/i.js").unwrap(), "changed");
}

#[test]
fn git_is_one_thing() {
    let t = Trial::new(&[(".git/HEAD", "1"), (".git/index", "1"), ("a", "1")]);
    let object = t.project.join(".git/objects");
    let task = t.begin();
    t.write(".git/HEAD", "2");
    t.write(".git/index", "2");
    t.write(".git/objects", "read-only, as git makes them");
    let mut rights = fs::metadata(&object).unwrap().permissions();
    rights.set_readonly(true);
    fs::set_permissions(&object, rights).unwrap();
    assert_eq!(t.undo.finish(&task).unwrap().changes, [change(Kind::Changed, ".git")]);
    t.write(".git/index", "by me");
    assert_eq!(t.undo.undo(&task, Edited::Ask).unwrap(), Outcome::Asks { edited: vec![".git".into()] });
    t.undo.undo(&task, Edited::Keep).unwrap();
    assert_eq!(t.read(".git/HEAD").unwrap(), "2");
    t.undo.bring_back(&task, Edited::Ask).unwrap();
    assert_eq!(t.undo.undo(&task, Edited::Replace).unwrap(), clean());
    assert_eq!((t.read(".git/HEAD").unwrap(), t.read(".git/index").unwrap(), object.exists()), ("1".into(), "1".into(), false));
}

#[test]
fn prometheus_closing_during_a_task_does_not_lose_the_undo() {
    let t = Trial::new(&[("a", "1")]);
    let task = t.begin();
    assert_eq!(t.undo.begin(&t.project).unwrap_err().code, "project_busy");
    t.write("a", "2");
    let again = Undo::new(t.undo.dir.clone());
    let next = again.begin(&t.project).unwrap().task;
    let s = again.summary(&task).unwrap();
    assert!(s.cut_short && s.state == State::Done);
    assert_eq!(again.undo(&task, Edited::Ask).unwrap_err().code, "project_busy");
    again.forget(&next).unwrap();
    again.undo(&task, Edited::Ask).unwrap();
    assert_eq!(t.read("a").unwrap(), "1");
    let task = again.begin(&t.project).unwrap().task;
    assert!(Undo::new(t.undo.dir.clone()).finish(&task).unwrap().cut_short);
}

#[test]
fn a_damaged_copy_is_reported_and_the_file_stays() {
    let t = Trial::new(&[("a", "one"), ("b", "two")]);
    let task = t.begin();
    t.write("a", "changed");
    t.write("b", "changed");
    t.undo.finish(&task).unwrap();
    let hash = hex(&Sha256::digest(b"one"));
    let piece = t.undo.home(&fs::canonicalize(&t.project).unwrap()).dir.join("pieces").join(&hash[..2]).join(&hash);
    fs::write(&piece, "bad").unwrap();
    let failed = Outcome::Done(Report { kept: vec![], failed: vec!["a".into()] });
    assert_eq!(t.undo.undo(&task, Edited::Ask).unwrap(), failed);
    assert_eq!((t.read("a").unwrap(), t.read("b").unwrap()), ("changed".into(), "two".into()));
    assert_eq!(t.undo.summary(&task).unwrap().state, State::Undoing);
    // once the reason is gone, asking again finishes it
    fs::write(&piece, "one").unwrap();
    assert_eq!(t.undo.undo(&task, Edited::Ask).unwrap(), clean());
    assert_eq!(t.all().len(), 2);
    assert_eq!(t.read("a").unwrap(), "one");
}

#[test]
fn half_the_pc_is_never_copied() {
    let t = Trial::new(&[]);
    let refused = |p: &Path| t.undo.begin(p).unwrap_err().code;
    assert_eq!(refused(t.project.parent().unwrap()), "folder_refused");
    assert_eq!(refused(t.project.ancestors().last().unwrap()), "folder_refused");
    assert_eq!(refused(&t.project.join("nothing")), "folder_missing");
    for bad in ["", "a", "a.b", "..x", "../a.b", "a./b"] {
        assert_eq!(t.undo.summary(bad).unwrap_err().code, "cannot_undo");
    }
}

#[test]
fn only_the_last_tasks_are_kept_and_they_still_work() {
    let t = Trial::new(&[("a", "start")]);
    let mut tasks = vec![];
    for n in 0..KEEP + 3 {
        let task = t.begin();
        t.write("a", &format!("version {n}"));
        t.undo.finish(&task).unwrap();
        tasks.push(task);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let last = t.begin();
    t.undo.finish(&last).unwrap();
    assert_eq!(t.undo.summary(&tasks[0]).unwrap_err().code, "cannot_undo");
    let home = t.undo.home(&fs::canonicalize(&t.project).unwrap());
    assert_eq!(home.tasks().len(), KEEP);
    let task = &tasks[4];
    assert_eq!(t.undo.undo(task, Edited::Replace).unwrap(), clean());
    assert_eq!(t.read("a").unwrap(), "version 3");
}

/// Makes a link to a folder the way a program without special rights can.
fn link_folder(to: &Path, at: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap();
    #[cfg(windows)]
    assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap().status.success());
}

#[test]
fn nothing_is_read_or_written_through_a_link_that_leads_outside() {
    let t = Trial::new(&[("src/a.txt", "mine")]);
    let outside = t.project.parent().unwrap().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("a.txt"), "private").unwrap();
    let task = t.begin();
    fs::remove_dir_all(t.project.join("src")).unwrap();
    link_folder(&outside, &t.project.join("src"));
    assert_eq!(t.undo.finish(&task).unwrap().changes.len(), 2);

    // the link points elsewhere now, so it counts as changed since
    let link = t.project.join("src");
    if cfg!(windows) { fs::remove_dir(&link).unwrap() } else { fs::remove_file(&link).unwrap() }
    let other = t.project.parent().unwrap().join("other");
    fs::create_dir(&other).unwrap();
    link_folder(&other, &link);
    assert_eq!(t.undo.undo(&task, Edited::Ask).unwrap(), Outcome::Asks { edited: vec!["src".into()] });
    let kept = t.undo.undo(&task, Edited::Keep).unwrap();
    assert_eq!(kept, Outcome::Done(Report { kept: vec!["src".into()], failed: vec![] }));
    assert_eq!(fs::read_dir(&other).unwrap().count(), 0);

    assert_eq!(t.undo.bring_back(&task, Edited::Ask).unwrap(), clean());
    assert_eq!(t.undo.undo(&task, Edited::Replace).unwrap(), clean());
    assert_eq!(t.read("src/a.txt").unwrap(), "mine");
    assert_eq!(fs::read_to_string(outside.join("a.txt")).unwrap(), "private");
}

/// Many random tasks: undo always gives back exactly what was there, and bringing back what came after.
#[test]
fn whatever_happens_in_a_task_undo_is_exact() {
    let mut seed = 7u64;
    let mut pick = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let t = Trial::new(&[]);
    for round in 0..60 {
        let (mut before, mut task) = (BTreeMap::new(), String::new());
        for part in 0..2 {
            for step in 0..12 {
                // few names, so files become folders and the other way round
                let deep = 1 + pick(3);
                let path = (0..deep).map(|_| ["a", "b", "c", "É d"][pick(4) as usize]).collect::<Vec<_>>().join("/");
                let full = t.project.join(&path);
                match pick(4) {
                    0 if full.is_dir() => fs::remove_dir_all(&full).unwrap(),
                    0 | 1 if full.is_file() => fs::remove_file(&full).unwrap(),
                    2 => drop(fs::create_dir_all(&full)),
                    _ => {
                        if fs::create_dir_all(full.parent().unwrap()).is_ok() {
                            let _ = fs::write(&full, format!("{round} {step} {}", pick(3)));
                        }
                    }
                }
            }
            if part == 0 {
                before = t.all();
                task = t.begin();
            }
        }
        let after = t.all();
        t.undo.finish(&task).unwrap();
        assert_eq!(t.undo.undo(&task, Edited::Ask).unwrap(), clean(), "round {round}");
        assert_eq!(t.all(), before, "round {round}");
        assert_eq!(t.undo.bring_back(&task, Edited::Ask).unwrap(), clean(), "round {round}");
        assert_eq!(t.all(), after, "round {round}");
    }
}

/// Not a check, a measurement: `cargo test --release -p prometheus-core big_project -- --ignored --nocapture`
#[test]
#[ignore]
fn how_long_a_big_project_takes() {
    let t = Trial::new(&[]);
    for n in 0..10_000 {
        t.write(&format!("folder {}/{n}.txt", n / 100), &format!("{n} ").repeat(3_000));
    }
    let time = |what: &str, since: std::time::Instant| println!("{what}: {:.1} s", since.elapsed().as_secs_f32());
    let at = std::time::Instant::now();
    let task = t.begin();
    time("first copy", at);
    (0..100).for_each(|n| t.write(&format!("folder 1/{n}.txt"), "changed"));
    let at = std::time::Instant::now();
    t.undo.finish(&task).unwrap();
    time("looking for changes", at);
    let at = std::time::Instant::now();
    t.undo.undo(&task, Edited::Ask).unwrap();
    time("undo", at);
    std::thread::sleep(std::time::Duration::from_secs(3));
    t.undo.finish(&t.begin()).unwrap();
    let at = std::time::Instant::now();
    t.begin();
    time("next copy", at);
}
