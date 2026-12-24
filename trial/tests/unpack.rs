//! A zip the person gave, unpacked into the folder of a project.

mod common;
use base64::{engine::general_purpose::STANDARD, Engine};
use common::*;
use serde_json::{json, Value};
use std::fs;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use zip::write::SimpleFileOptions;

const PNG: &[u8] = &[0x89, 0x50, 0x4e, 0x47, 0, 1, 2, 3];

fn pack(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(vec![]));
    for (name, words) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(words).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

struct Work {
    t: Trial,
    project: String,
    _folder: tempfile::TempDir,
    at: PathBuf,
}

impl Work {
    async fn new() -> Work {
        let t = Trial::new(&["strata"]).await;
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path().join("boat");
        fs::create_dir(&at).unwrap();
        let project = t.call("save_project", json!({ "name": "Boat" })).await["id"].as_str().unwrap().to_string();
        t.app.set_folder(&project, &at).unwrap();
        Work { t, project, _folder: folder, at }
    }

    /// Adds a zip the way the screen does, in pieces.
    async fn give(&self, name: &str, zip: &[u8]) -> String {
        let found = json!({ "files": [], "left": ["a.png"] });
        let f = self.t.call("add_file", json!({ "name": name, "mime": "application/zip", "size": zip.len(), "zip": found, "follows": true })).await;
        let id = f["id"].as_str().unwrap().to_string();
        let half = zip.len() / 2;
        for (at, piece, last) in [(0, &zip[..half], false), (half, &zip[half..], true)] {
            self.t.call("add_zip_piece", json!({ "id": id, "at": at, "piece": STANDARD.encode(piece), "last": last })).await;
        }
        id
    }

    async fn unpack(&self, chat: Option<&str>, files: &[&str], how: Value) -> Value {
        let v = self.t.call("ask", json!({ "chatId": chat, "projectId": self.project, "text": format!("Use: unpack_zip {how}"), "files": files, "model": QWEN, "effort": "off" })).await;
        self.t.done(v["chat"]["id"].as_str().unwrap()).await
    }

    fn read(&self, path: &str) -> Option<Vec<u8>> {
        fs::read(self.at.join(path)).ok()
    }

    fn kept(&self) -> usize {
        fs::read_dir(self.t.folder.path().join("zips")).map_or(0, |d| d.count())
    }
}

#[tokio::test]
async fn everything_in_a_zip_goes_into_the_folder_and_can_be_undone() {
    let w = Work::new().await;
    let id = w.give("game.zip", &pack(&[("game/index.html", b"<h1>"), ("game/art/ship.png", PNG), ("game/.env", b"KEY=1"), ("game/.git/hooks/post-commit", b"evil"), ("__MACOSX/game/._a", b"x")])).await;
    let m = w.unpack(None, &[&id], json!({ "zip": "game.zip" })).await;
    assert_eq!((&m["steps"][0]["state"], &m["steps"][0]["shown"]["count"]), (&json!("done"), &json!(3)), "{m}");
    assert_eq!((w.read("index.html").as_deref(), w.read("art/ship.png").as_deref()), (Some(&b"<h1>"[..]), Some(PNG)));
    assert!(!w.at.join(".git").exists() && !w.at.join("game").exists() && !w.at.join("__MACOSX").exists());
    let said = m["body"].as_str().unwrap();
    assert!(said.contains("There is no folder game") && said.contains(".git folder was left out"), "{said}");
    assert_eq!(m["changes"]["changes"].as_array().unwrap().len(), 3);

    // a second time in the same chat, what is there is not replaced by accident
    let chat = m["chatId"].as_str().unwrap();
    fs::write(w.at.join("index.html"), "mine").unwrap();
    let again = w.unpack(Some(chat), &[], json!({ "zip": "game" })).await;
    assert_eq!(again["steps"][0]["state"], "failed");
    let deeper = w.unpack(Some(chat), &[], json!({ "zip": "game.zip", "folder": "old" })).await;
    assert_eq!((&deeper["steps"][0]["state"], w.read("old/index.html").as_deref()), (&json!("done"), Some(&b"<h1>"[..])));
    let over = w.unpack(Some(chat), &[], json!({ "zip": "game.zip", "folder": "old", "replace": true })).await;
    assert_eq!(over["steps"][0]["state"], "done");
    w.t.call("undo_changes", json!({ "id": deeper["id"], "edited": "replace" })).await;
    assert_eq!((w.read("old/index.html"), w.read("index.html").as_deref()), (None, Some(&b"mine"[..])));

    assert_eq!(w.kept(), 1);
    w.t.call("delete_chat", json!({ "id": chat })).await;
    assert_eq!(w.kept(), 0, "and it goes with its chat");
}

#[tokio::test]
async fn nothing_in_a_zip_gets_out_of_the_folder() {
    let w = Work::new().await;
    for evil in ["../out.txt", "a/../../out.txt", "/out.txt", "C:/out.txt", "..\\out.txt"] {
        let id = w.give("evil.zip", &pack(&[("fine.txt", b"fine"), (evil, b"out")])).await;
        let m = w.unpack(None, &[&id], json!({ "zip": "evil.zip" })).await;
        assert_eq!(m["steps"][0]["state"], "failed", "{evil}");
        assert!(w.read("fine.txt").is_none() && !w.at.join("../out.txt").exists(), "{evil}");
    }
    // a link in the project that leads out is not followed either
    #[cfg(unix)]
    {
        let away = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(away.path(), w.at.join("away")).unwrap();
        let id = w.give("deep.zip", &pack(&[("away/x.txt", b"x"), ("b.txt", b"b")])).await;
        let m = w.unpack(None, &[&id], json!({ "zip": "deep.zip" })).await;
        assert_eq!((&m["steps"][0]["shown"]["count"], w.read("b.txt").as_deref()), (&json!(1), Some(&b"b"[..])));
        assert!(!away.path().join("x.txt").exists());
    }
}

#[tokio::test]
async fn a_zip_that_did_not_come_whole_is_not_offered() {
    let w = Work::new().await;
    let zip = pack(&[("a.txt", b"a")]);
    let f = w.t.call("add_file", json!({ "name": "half.zip", "mime": "application/zip", "size": 1, "zip": { "files": [{ "name": "a.txt", "text": "a" }], "left": [] } })).await;
    let piece = |id: &Value, at: usize, last: bool| json!({ "id": id, "at": at, "piece": STANDARD.encode(&zip), "last": last });
    w.t.call("add_zip_piece", piece(&f["id"], 0, false)).await;
    assert_eq!(w.t.code("add_zip_piece", piece(&f["id"], 3, true)).await, "bad_file", "a piece is missing");
    w.unpack(None, &[f["id"].as_str().unwrap()], json!({ "zip": "half.zip" })).await;
    let offered = w.t.world.state.questions("strata")[0]["tools"].to_string();
    assert!(offered.contains("show_app") && !offered.contains("unpack_zip"), "{offered}");
    // nor can another file take the place of a zip, or a name lead somewhere
    let words = w.t.call("add_file", json!({ "name": "a.txt", "mime": "text/plain", "size": 1, "text": "a" })).await;
    assert_eq!(w.t.code("add_zip_piece", piece(&words["id"], 0, true)).await, "bad_file");
    assert!(w.t.try_call("add_zip_piece", piece(&json!("../../x"), 0, true)).await.is_err());
}
