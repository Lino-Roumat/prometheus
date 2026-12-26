//! A model that shows a file of the project, and changes one.

mod common;
use common::*;
use prometheus_core::events::Event;
use serde_json::{json, Value};

struct Shelf {
    t: Trial,
    project: String,
}

impl Shelf {
    async fn new(files: &[(&str, &str)]) -> Shelf {
        let t = Trial::new(&["strata"]).await;
        let project = t.call("save_project", json!({ "name": "Ship" })).await["id"].as_str().unwrap().to_string();
        let me = Shelf { t, project };
        for (name, text) in files {
            me.add(json!({ "name": name, "mime": if name.ends_with(".pdf") { "application/pdf" } else { "text/plain" }, "size": text.len(), "text": text })).await;
        }
        me
    }

    async fn add(&self, file: Value) -> Value {
        let f = self.t.call("add_file", file).await;
        self.t.call("add_project_file", json!({ "id": self.project, "file": f["id"] })).await
    }

    /// Asks something in a new chat of the project, and returns the answer.
    async fn ask(&self, words: &str) -> Value {
        let v = self.t.call("ask", json!({ "projectId": self.project, "text": words, "model": QWEN, "effort": "off" })).await;
        self.t.done(v["chat"]["id"].as_str().unwrap()).await
    }

    /// The step of a tool, and what the model was told.
    async fn does(&self, tool: &str, inputs: Value) -> (Value, String) {
        let m = self.ask(&format!("Use: {tool} {inputs}")).await;
        (m["steps"][0].clone(), m["body"].as_str().unwrap().split_once("I found: ").unwrap().1.trim().into())
    }

    async fn file(&self, name: &str) -> Value {
        let all = self.t.call("projects", json!({})).await;
        all[0]["files"].as_array().unwrap().iter().find(|f| f["name"] == name).unwrap().clone()
    }

    async fn says(&self, name: &str) -> String {
        self.t.call("file_words", json!({ "id": self.file(name).await["id"] })).await.as_str().unwrap().into()
    }

    async fn undo(&self, step: &Value) -> Result<Value, prometheus_core::problem::Problem> {
        self.t.try_call("undo_step", json!({ "id": step["id"] })).await
    }

    fn offered(&self) -> Vec<Value> {
        self.t.world.state.questions("strata").pop().unwrap()["tools"].as_array().unwrap().iter().map(|t| t["function"].clone()).collect()
    }
}

const PLAN: &str = "# Roadmap\n\nAct 1: the harbour\nAct 2: the storm\n";

#[tokio::test]
async fn a_file_is_shown_and_read_only_when_its_words_are_not_known() {
    let s = Shelf::new(&[("roadmap.html", "<h1>Roadmap</h1>"), ("Act 1.md", "The harbour")]).await;
    let (step, said) = s.does("show_project_file", json!({ "name": "the roadmap" })).await;
    assert_eq!(step["shown"], json!({ "did": "show", "file": s.file("roadmap.html").await["id"], "name": "roadmap.html" }));
    // it stands in the instructions already
    assert!(said.starts_with("The person sees roadmap.html now. You know") && !said.contains("<h1>"), "{said}");
    let spec = s.offered().into_iter().find(|t| t["name"] == "show_project_file").unwrap();
    assert_eq!(spec["parameters"]["properties"]["name"]["enum"], json!(["roadmap.html", "Act 1.md"]));

    let (step, said) = s.does("show_project_file", json!({ "name": "act 3" })).await;
    assert_eq!((&step["state"], said.as_str()), (&json!("failed"), "The project has no file called \"act 3\". There are: roadmap.html, Act 1.md."));

    // one that is too long to come with every question is read in parts
    let long: String = (1..=9000).map(|n| format!("Line {n} of the log of the ship\n")).collect();
    s.add(json!({ "name": "log.txt", "mime": "text/plain", "size": long.len(), "text": long })).await;
    let (_, said) = s.does("show_project_file", json!({ "name": "log.txt" })).await;
    assert!(said.contains("log.txt, lines 1 to ") && said.contains("Line 1 of the log"), "{}", &said[..300]);
    let next = said.split_once("[Read on with from_line ").unwrap().1.split_once(']').unwrap().0.to_string();
    let (_, said) = s.does("show_project_file", json!({ "name": "log.txt", "from_line": next })).await;
    assert!(said.contains(&format!("log.txt, lines {next} to ")) && said.contains(&format!("Line {next} of the log")));
}

#[tokio::test]
async fn a_change_is_saved_at_once_and_can_be_taken_back() {
    let s = Shelf::new(&[("plan.md", PLAN)]).await;
    let more = json!({ "name": "plan.md", "old_text": "Act 2: the storm", "new_text": "Act 2: the storm\nAct 3: the island" });
    let (step, said) = s.does("change_project_file", more).await;
    assert_eq!((&step["shown"]["added"], &step["shown"]["removed"]), (&json!(1), &json!(0)));
    assert!(step["shown"]["diff"].as_str().unwrap().contains("+Act 3: the island") && said.starts_with("plan.md is changed and saved: 1 lines added, 0 removed."), "{said}");
    assert_eq!(s.says("plan.md").await, format!("{PLAN}Act 3: the island\n"));
    // the screens hear of it, and what it said before is still there
    let file = s.file("plan.md").await;
    let heard = s.t.events.lock().unwrap().iter().any(|e| matches!(e, Event::Project { project } if project.files[0].versions == 1));
    assert!(heard && file["versions"] == 1 && file["changedAt"].is_i64(), "{file}");
    assert_eq!(s.t.call("file_words", json!({ "id": file["id"], "version": 0 })).await, PLAN);
    // the next question comes with the new words
    s.ask("what is in it?").await;
    assert!(s.t.world.state.questions("strata").pop().unwrap()["messages"][0]["content"].as_str().unwrap().contains("Act 3: the island"));

    let (second, _) = s.does("change_project_file", json!({ "name": "plan.md", "text": "Nothing yet" })).await;
    // the first change can't go before the one that was built on it
    assert_eq!(s.undo(&step).await.unwrap_err().code, "undo_late");
    s.undo(&second).await.unwrap();
    s.undo(&step).await.unwrap();
    assert_eq!((s.says("plan.md").await.as_str(), &s.file("plan.md").await["versions"]), (PLAN, &Value::Null));
}

#[tokio::test]
async fn what_is_added_takes_nothing_away() {
    let page = "<ul>\n  <li>Act 1</li>\n  <li>Act 2</li>\n</ul>\n<p>End</p>";
    let s = Shelf::new(&[("plan.html", page)]).await;
    // half a line is enough to say where, and nearly the same line too
    for (after, new, now) in [
        ("<li>Act 2", "  <li>Act 3</li>\n", "<ul>\n  <li>Act 1</li>\n  <li>Act 2</li>\n  <li>Act 3</li>\n</ul>\n<p>End</p>"),
        ("<ul>\n<li>Act 1</li>", "<li>Act 1b</li>", "<ul>\n  <li>Act 1</li>\n  <li>Act 1b</li>\n  <li>Act 2</li>\n  <li>Act 3</li>\n</ul>\n<p>End</p>"),
        // without a place, at the end
        ("", "<p>Credits</p>", "<ul>\n  <li>Act 1</li>\n  <li>Act 1b</li>\n  <li>Act 2</li>\n  <li>Act 3</li>\n</ul>\n<p>End</p>\n<p>Credits</p>\n"),
    ] {
        let (step, said) = s.does("add_to_project_file", json!({ "name": "plan.html", "after": after, "new_text": new })).await;
        assert_eq!((s.says("plan.html").await.as_str(), &step["shown"]["removed"]), (now, &json!(0)), "{said}");
    }
    for (after, why) in [("<li>", "These lines are there 4 times"), ("<li>Act 9</li>\n<p>Nothing</p>", "These lines are not in the file")] {
        let (step, said) = s.does("add_to_project_file", json!({ "name": "plan.html", "after": after, "new_text": "x" })).await;
        assert!(step["state"] == "failed" && said.contains(why), "{said}");
    }
}

#[tokio::test]
async fn what_is_there_already_is_not_added_once_more() {
    let scenes = "1. The hut: the hermit asks for a favour.\n2. The bridge: it falls behind the hero.";
    let s = Shelf::new(&[("act.md", scenes)]).await;
    let (step, said) = s.does("add_to_project_file", json!({ "name": "act.md", "new_text": format!("{scenes}\n3. The cave.") })).await;
    assert!(step["state"] == "failed" && said.contains("Give only the new lines"), "{said}");
    assert_eq!(s.says("act.md").await, scenes);
}

#[tokio::test]
async fn all_changes_of_an_answer_go_back_together() {
    let s = Shelf::new(&[("plan.md", &PLAN.replace('\n', "\r\n"))]).await;
    let one = json!({ "name": "plan.md", "old_text": "Act 1: the harbour", "new_text": "Act 1: the port" });
    let two = json!({ "name": "plan.md", "old_text": "the storm", "new_text": "the island" });
    let m = s.ask(&format!("Use: change_project_file {one} + change_project_file {two} then show_project_file {{}}")).await;
    // Windows line ends stay
    assert_eq!(s.says("plan.md").await, "# Roadmap\r\n\r\nAct 1: the port\r\nAct 2: the island\r\n");
    assert_eq!(s.file("plan.md").await["versions"], 1);
    // it was changed since the question, so the words come along
    assert!(m["body"].as_str().unwrap().contains("Act 1: the port\nAct 2: the island"), "{m}");
    s.undo(&m["steps"][0]).await.unwrap();
    assert_eq!(s.says("plan.md").await, PLAN.replace('\n', "\r\n"));
    let c = s.t.chat(m["chatId"].as_str().unwrap()).await;
    let steps = c["messages"][1]["steps"].as_array().unwrap();
    assert!(steps[..2].iter().all(|s| s["shown"]["undone"] == true && s["shown"]["back"].is_null()) && steps[2]["shown"]["undone"].is_null(), "{steps:?}");
    // and the model hears of it
    s.t.ask(Some(m["chatId"].as_str().unwrap()), QWEN, "and now?").await;
    s.t.done(m["chatId"].as_str().unwrap()).await;
    assert_eq!(s.t.world.state.questions("strata").pop().unwrap()["messages"].to_string().matches("took this back afterwards").count(), 2);
}

#[tokio::test]
async fn what_can_not_be_changed_says_why() {
    let s = Shelf::new(&[("plan.md", PLAN), ("sea.pdf", "[Page 1]\nWaves")]).await;
    s.add(json!({ "name": "map.png", "mime": "image/png", "size": 4, "data": "AAAA" })).await;
    for (inputs, why) in [
        (json!({ "name": "sea.pdf", "text": "x" }), "is a PDF"),
        (json!({ "name": "map", "text": "x" }), "is a picture"),
        (json!({ "name": "plan.md", "old_text": "Act 7", "new_text": "Act 8" }), "old_text is not in the file"),
        (json!({ "name": "plan.md" }), "Nothing was changed yet."),
        (json!({ "text": "x" }), "Give the name of the file."),
    ] {
        let (step, said) = s.does("change_project_file", inputs).await;
        assert!(step["state"] == "failed" && said.contains(why), "{said}");
    }
    let (step, said) = s.does("change_project_file", json!({ "name": "plan.md", "text": PLAN })).await;
    assert!(step["shown"]["same"] == true && step["shown"]["back"].is_null() && said.contains("already says"), "{step}");
    assert_eq!(s.says("plan.md").await, PLAN);
}

#[tokio::test]
async fn only_a_project_with_files_has_these_tools() {
    let s = Shelf::new(&[]).await;
    s.ask("hello").await;
    assert!(!s.offered().iter().any(|t| t["name"].as_str().unwrap().ends_with("_project_file")));
}

#[tokio::test]
async fn what_is_done_in_a_file_that_runs_is_kept_with_it() {
    let s = Shelf::new(&[("game.html", "<script></script>")]).await;
    let file = s.file("game.html").await["id"].as_str().unwrap().to_string();
    let id = json!({ "id": format!("file/{file}") });
    s.t.call("creation_keep", json!({ "id": id["id"], "changes": { "score": "7", "name": "Lea" } })).await;
    s.t.call("creation_keep", json!({ "id": id["id"], "changes": { "name": null } })).await;
    assert_eq!(s.t.call("creation_kept", id.clone()).await, json!({ "score": "7" }));
    s.t.call("creation_forget", id.clone()).await;
    assert_eq!(s.t.call("creation_kept", id.clone()).await, json!({}));
    s.t.call("creation_keep", json!({ "id": id["id"], "changes": { "score": "8" } })).await;
    s.t.call("remove_project_file", json!({ "id": s.project, "file": file })).await;
    assert_eq!(s.t.code("creation_keep", json!({ "id": id["id"], "changes": { "score": "9" } })).await, "not_found");
}

#[tokio::test]
async fn one_long_project_line_can_be_read_to_its_end() {
    let text = format!("{}End of file", "a".repeat(200_000));
    let s = Shelf::new(&[("one.txt", &text)]).await;
    let (_, first) = s.does("show_project_file", json!({ "name": "one.txt" })).await;
    assert!(first.contains("[Read on with from_line 1, from_char "));
    let (_, last) = s.does("show_project_file", json!({ "name": "one.txt", "from_line": 1, "from_char": 200001 })).await;
    assert!(last.ends_with("End of file"));
}

#[tokio::test]
async fn export_preserves_file_history_without_the_editing_chat() {
    use std::io::Read;
    let s = Shelf::new(&[("game.html", "<p>before</p>")]).await;
    let file = s.file("game.html").await["id"].as_str().unwrap().to_string();
    s.t.call("creation_keep", json!({ "id": format!("file/{file}"), "changes": { "score": "42" } })).await;
    s.does("change_project_file", json!({"name":"game.html","text":"<p>after</p>"})).await;
    let chats = s.t.call("start", json!({})).await;
    s.t.call("delete_chat", json!({"id":chats["chats"][0]["id"]})).await;
    let to = s.t.folder.path().join("all.zip");
    assert_eq!(s.t.app.export(&to).await.unwrap(), 0);
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&to).unwrap()).unwrap();
    let mut read = |name: &str| {
        let mut words = String::new();
        zip.by_name(name).unwrap().read_to_string(&mut words).unwrap();
        words
    };
    let manifest: Value = serde_json::from_str(&read("everything.json")).unwrap();
    let history = &manifest["fileHistory"][&file];
    assert_eq!(history["kept"], json!({ "score": "42" }));
    assert_eq!(read(history["versions"][0]["path"].as_str().unwrap()), "<p>before</p>");
    assert_eq!(read("Projects/Ship/Files/game.html"), "<p>after</p>");
}
