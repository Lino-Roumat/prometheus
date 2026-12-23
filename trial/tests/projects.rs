//! Projects: what they keep, and what the model gets from them.

mod common;
use common::*;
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
async fn chats_move_in_and_out_and_stay_when_the_project_goes() {
    let t = Trial::new(&["ollama"]).await;
    let p = project(&t, json!({ "name": "One" })).await;
    let file = add_text(&t, &p, "a.txt", "a").await;
    let chat = t.ask(None, GEMMA, "hello").await;
    t.done(&chat).await;
    assert_eq!(t.call("change_chat", json!({ "id": chat, "projectId": p })).await["projectId"], *p);
    // another change leaves it there
    assert_eq!(t.call("change_chat", json!({ "id": chat, "pinned": true })).await["projectId"], *p);
    assert_eq!(t.call("change_chat", json!({ "id": chat, "projectId": "" })).await["projectId"], Value::Null);
    t.call("change_chat", json!({ "id": chat, "projectId": p })).await;
    t.call("delete_project", json!({ "id": p })).await;
    assert_eq!(t.call("projects", json!({})).await, json!([]));
    assert_eq!(t.chat(&chat).await["chat"]["projectId"], Value::Null);
    assert_eq!(t.code("add_project_file", json!({ "id": p, "file": file })).await, "storage");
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
