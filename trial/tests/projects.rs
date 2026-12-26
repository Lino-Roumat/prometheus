//! Projects: what they keep, and what the model gets from them.

mod common;
use common::game::asking;
use common::*;
use prometheus_core::events::Event;
use serde_json::{json, Value};
use std::io::Read;

async fn project(t: &Trial, change: Value) -> String {
    t.call("save_project", change).await["id"].as_str().unwrap().into()
}

async fn add_text(t: &Trial, project: &str, name: &str, text: &str) -> String {
    let f = t.call("add_file", json!({ "name": name, "mime": "text/plain", "size": text.len(), "text": text })).await;
    t.call("add_project_file", json!({ "id": project, "file": f["id"] })).await;
    f["id"].as_str().unwrap().into()
}

async fn add_picture(t: &Trial, project: &str) {
    let f = t.call("add_file", json!({ "name": "map.png", "mime": "image/png", "size": 4, "data": "AAAA" })).await;
    t.call("add_project_file", json!({ "id": project, "file": f["id"] })).await;
}

async fn ask_in(t: &Trial, project: &str, model: &str, text: &str) -> (String, Value) {
    let v = t.call("ask", json!({ "projectId": project, "text": text, "model": model, "effort": "off" })).await;
    let id: String = v["chat"]["id"].as_str().unwrap().into();
    assert_eq!(v["chat"]["projectId"], project);
    let m = t.done(&id).await;
    (id, m)
}

fn sent(t: &Trial) -> Value {
    t.world.state.questions("ollama").last().unwrap()["messages"].clone()
}

#[tokio::test]
async fn its_instructions_and_files_reach_the_model_and_only_in_its_chats() {
    let t = Trial::new(&["ollama"]).await;
    let p = project(&t, json!({ "name": " Shader ", "about": "Water", "instructions": "Use plain words." })).await;
    add_text(&t, &p, "water.glsl", "float height = 0.06;").await;
    let (chat, m) = ask_in(&t, &p, GEMMA, "how high?").await;
    assert_eq!(m["filesLeft"], Value::Null);
    let system = sent(&t)[0]["content"].as_str().unwrap().to_string();
    for part in ["\"Shader\"", "Water", "Use plain words.", "<file name=\"water.glsl\">\nfloat height = 0.06;"] {
        assert!(system.contains(part), "{part} is missing in {system}");
    }
    // a change counts from the next question on
    t.call("save_project", json!({ "id": p, "instructions": "Be brief." })).await;
    t.ask(Some(&chat), GEMMA, "and now?").await;
    t.done(&chat).await;
    assert!(sent(&t)[0]["content"].as_str().unwrap().contains("Be brief."));

    let other = t.ask(None, GEMMA, "outside").await;
    t.done(&other).await;
    assert!(!sent(&t).to_string().contains("water.glsl"));
}

#[tokio::test]
async fn long_files_give_the_parts_that_fit_the_question_and_it_is_said() {
    let t = Trial::new(&["ollama"]).await;
    let p = project(&t, json!({ "name": "Sea" })).await;
    let filler = "The tide rises and falls twice a day along most coasts.\n";
    add_text(&t, &p, "notes.md", &format!("{}The lighthouse keeper is Maren.\n{}", filler.repeat(1500), filler.repeat(1500))).await;
    add_text(&t, &p, "short.md", "Boats leave at nine.").await;
    let (chat, m) = ask_in(&t, &p, GEMMA, "Who keeps the lighthouse?").await;
    assert_eq!(m["filesLeft"], json!({ "partial": 1, "attached": 0, "pictures": 0 }));
    let all = sent(&t).to_string();
    assert!(all.contains("keeper is Maren") && all.contains("notes.md, short.md"));
    assert!(all.len() < 40_000, "{}", all.len());
    // the parts are not saved in the chat
    assert_eq!(t.chat(&chat).await["messages"][0]["body"], "Who keeps the lighthouse?");
}

#[tokio::test]
async fn pictures_go_to_models_that_see_and_others_say_so() {
    let t = Trial::new(&["ollama"]).await;
    let p = project(&t, json!({ "name": "Map" })).await;
    add_picture(&t, &p).await;
    let (_, m) = ask_in(&t, &p, GEMMA, "where?").await;
    assert_eq!(m["filesLeft"], Value::Null);
    assert_eq!(sent(&t).as_array().unwrap().last().unwrap()["images"], json!(["AAAA"]));
    let (_, m) = ask_in(&t, &p, "ollama::qwen3:8b", "where?").await;
    assert_eq!(m["filesLeft"], json!({ "partial": 0, "attached": 0, "pictures": 1 }));
    assert!(!sent(&t).to_string().contains("AAAA"));
}

#[tokio::test]
async fn chats_move_in_and_out_and_go_with_the_project_they_are_in() {
    let t = Trial::new(&["ollama"]).await;
    let p = project(&t, json!({ "name": "One" })).await;
    let file = add_text(&t, &p, "a.txt", "a").await;
    let chat = t.ask(None, GEMMA, "hello").await;
    t.done(&chat).await;
    let (out, _) = ask_in(&t, &p, GEMMA, "keep me").await;
    t.call("change_chat", json!({ "id": out, "projectId": "" })).await;
    assert_eq!(t.call("change_chat", json!({ "id": chat, "projectId": p })).await["projectId"], *p);
    // another change leaves it there
    assert_eq!(t.call("change_chat", json!({ "id": chat, "pinned": true })).await["projectId"], *p);
    assert_eq!(t.call("change_chat", json!({ "id": chat, "projectId": "" })).await["projectId"], Value::Null);
    t.call("change_chat", json!({ "id": chat, "projectId": p })).await;
    t.call("delete_project", json!({ "id": p })).await;
    assert_eq!(t.call("projects", json!({})).await, json!([]));
    assert_eq!(t.code("chat", json!({ "id": chat })).await, "not_found");
    assert_eq!(t.chat(&out).await["messages"][0]["body"], "keep me");
    assert_eq!(t.code("add_project_file", json!({ "id": p, "file": file })).await, "storage");
    assert_eq!(t.code("delete_project", json!({ "id": p })).await, "not_found");
}

#[tokio::test(flavor = "multi_thread")]
async fn everything_in_a_project_goes_with_it_and_nothing_else() {
    let t = Trial::new(&["ollama"]).await;
    let (p, other) = (project(&t, json!({ "name": "Sea" })).await, project(&t, json!({ "name": "Land" })).await);
    let gone = add_text(&t, &p, "sea.txt", "tides").await;
    let shared = add_text(&t, &p, "both.txt", "sand").await;
    t.call("add_project_file", json!({ "id": other, "file": shared })).await;

    let (main, _) = {
        let v = t.call("ask", json!({ "projectId": p, "main": true, "text": "seaweed", "model": GEMMA, "effort": "off" })).await;
        let id = v["chat"]["id"].as_str().unwrap().to_string();
        (id.clone(), t.done(&id).await)
    };
    let (away, _) = ask_in(&t, &p, GEMMA, "seaweed in the archive").await;
    t.call("change_chat", json!({ "id": away, "archived": true })).await;
    let (made, m) = ask_in(&t, &p, GEMMA, "code").await;
    let creation = format!("{}/6", m["id"].as_str().unwrap());
    t.call("creation_keep", json!({ "id": creation, "changes": { "days": "1" } })).await;
    let (stays, _) = ask_in(&t, &other, GEMMA, "seaweed on land").await;
    // it is still being answered, and another one waits for its turn
    let slow = |text: &'static str| t.call("ask", json!({ "projectId": p, "text": text, "model": GEMMA, "effort": "off" }));
    let running = slow("slowly one").await["chat"]["id"].clone();
    let waiting = slow("slowly two").await["chat"]["id"].clone();

    t.call("delete_project", json!({ "id": p })).await;
    for chat in [json!(main), json!(away), json!(made), running, waiting] {
        assert_eq!(t.code("chat", json!({ "id": chat })).await, "not_found");
    }
    let start = t.call("start", json!({})).await;
    let ids = |what: &str| start[what].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!((ids("projects"), ids("chats")), (vec![other], vec![stays.clone()]));
    assert_eq!((&start["busy"], &start["waiting"]), (&json!([]), &json!([])));
    assert_eq!(start["projects"][0]["files"][0]["id"], *shared);
    assert_eq!(t.code("file_words", json!({ "id": gone })).await, "not_found");
    assert_eq!(t.call("creation_kept", json!({ "id": creation })).await, json!({}));
    assert_eq!(t.call("creations", json!({ "from": 0 })).await["chats"], json!([]));
    let found = t.call("search", json!({ "text": "seaweed" })).await;
    assert!(found.as_array().unwrap().iter().all(|f| f["chatId"] == *stays) && !found.as_array().unwrap().is_empty(), "{found}");
    // the model app is free again
    let next = t.ask(None, GEMMA, "hello").await;
    assert_eq!(t.done(&next).await["body"], "You said: hello");
    assert!(!t.events.lock().unwrap().iter().any(|e| matches!(e, Event::Problem { .. })));
}

#[tokio::test]
async fn files_are_dropped_only_when_nothing_needs_them() {
    let t = Trial::new(&["ollama"]).await;
    let p = project(&t, json!({ "name": "One" })).await;
    let waiting = t.call("add_file", json!({ "name": "w.txt", "mime": "text/plain", "size": 1, "text": "w" })).await["id"].clone();
    let shared = add_text(&t, &p, "a.txt", "a").await;
    let v = t.call("ask", json!({ "text": "q", "files": [shared], "model": GEMMA, "effort": "off" })).await;
    let chat = v["chat"]["id"].as_str().unwrap();
    t.done(chat).await;
    t.call("delete_chat", json!({ "id": chat })).await;
    // the project still has it, and the one in the message box can still be sent
    assert_eq!(t.call("projects", json!({})).await[0]["files"][0]["id"], *shared);
    let v = t.call("ask", json!({ "text": "q", "files": [waiting], "model": GEMMA, "effort": "off" })).await;
    t.done(v["chat"]["id"].as_str().unwrap()).await;
    assert_eq!(t.call("remove_project_file", json!({ "id": p, "file": shared })).await["files"], json!([]));
}

#[tokio::test]
async fn projects_are_exported() {
    let t = Trial::new(&["ollama"]).await;
    let p = project(&t, json!({ "name": "Start: a company", "instructions": "Be bold." })).await;
    add_text(&t, &p, "ideas.md", "x").await;
    let to = t.folder.path().join("all.zip");
    t.app.export(&to).await.unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&to).unwrap()).unwrap();
    let mut names: Vec<String> = zip.file_names().map(String::from).collect();
    names.sort();
    assert_eq!(names, ["Projects/Start a company/Files/ideas.md", "Projects/Start a company/Instructions.md", "everything.json"]);
    let mut all = String::new();
    zip.by_name("everything.json").unwrap().read_to_string(&mut all).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&all).unwrap()["projects"][0]["name"], "Start: a company");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_model_can_delete_the_project_it_is_asked_in() {
    let t = Trial::new(&["strata"]).await;
    let boat = project(&t, json!({ "name": "Boat" })).await;
    project(&t, json!({ "name": "Sea" })).await;
    let words = r#"Use: remove_from_prometheus {"what":"project","names":["Boat","Sea"],"how":"delete"}"#;
    let chat = t.call("ask", json!({ "projectId": boat, "text": words, "model": QWEN, "effort": "off" })).await["chat"]["id"].as_str().unwrap().to_string();
    let m = t.until(&chat, |m, _| asking(m).is_some()).await;
    let step = asking(&m).unwrap();
    assert_eq!(step["shown"]["ask"]["here"], true);
    t.call("reply", json!({ "id": step["id"], "yes": true })).await;
    wait_for("both to go", async || t.call("projects", json!({})).await == json!([])).await;
    assert_eq!(t.code("chat", json!({ "id": chat })).await, "not_found");
    wait_for("the screens to hear of it", async || t.events.lock().unwrap().iter().any(|e| matches!(e, Event::Elsewhere))).await;
    assert!(!t.events.lock().unwrap().iter().any(|e| matches!(e, Event::Problem { .. })));
}
