//! Finding, loading, switching and freeing models in every app.

mod common;
use axum::Router;
use common::*;
use prometheus_trial::sim::{World, KEY};
use serde_json::{json, Value};

fn source<'a>(all: &'a Value, id: &str) -> &'a Value {
    all.as_array().unwrap().iter().find(|s| s["id"] == id).unwrap_or_else(|| panic!("no {id}"))
}

fn names(s: &Value) -> Vec<&str> {
    s["models"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn every_open_app_is_found_with_its_models() {
    let t = Trial::new(&["strata", "ollama", "lmstudio", "llamacpp"]).await;
    let all = t.call("sources", json!({})).await;
    assert_eq!(names(source(&all, "strata")), ["Qwen 4 35B", "Gemma 4 12B", "broken-7b"]);
    assert_eq!(names(source(&all, "ollama")), ["gemma3", "qwen3:8b"]);
    assert_eq!(names(source(&all, "lmstudio")), ["GPT-OSS 20B", "Mistral Small"]);
    assert_eq!(names(source(&all, "llamacpp")), ["Qwen3-4B", "gemma-3-4b-it"]);
    assert!(all.as_array().unwrap().iter().all(|s| s["place"] == "local" && s["status"] == "ready"));
}

#[tokio::test]
async fn apps_that_are_not_here_are_not_shown() {
    let t = Trial::new(&[]).await;
    assert_eq!(t.call("sources", json!({})).await, json!([]));
}

#[tokio::test]
async fn other_programs_on_the_same_address_are_not_shown() {
    for page in ["<html>My site</html>", "{\"hello\":\"world\"}", ""] {
        let mut world = World::new(&[]).await;
        let on = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", on.local_addr().unwrap());
        // the empty one answers "not found" to everything
        let routes = if page.is_empty() { Router::new() } else { Router::new().fallback(move || async move { page }) };
        tokio::spawn(async move { axum::serve(on, routes).await.unwrap() });
        world.addresses.ollama = url.clone();
        world.addresses.lmstudio = url.clone();
        world.addresses.llamacpp = url;
        let folder = tempfile::tempdir().unwrap();
        let found = open(folder.path(), &world, &Default::default()).call("sources", json!({})).await.unwrap();
        assert_eq!(found, json!([]), "{page}");
    }
}

#[tokio::test]
async fn models_are_loaded_and_switched_when_asked() {
    let t = Trial::new(&["strata", "lmstudio", "llamacpp"]).await;
    let pairs = [
        ("strata::qwen4-35b", "strata::gemma4-12b"),
        ("lmstudio::mistral-small", "lmstudio::openai/gpt-oss-20b"),
        ("llamacpp::ggml-org/Qwen3-4B-GGUF:Q4_K_M", "llamacpp::ggml-org/gemma-3-4b-it-GGUF:Q4_K_M"),
    ];
    for (one, two) in pairs {
        let id = t.ask(None, one, "hi").await;
        assert_eq!(t.done(&id).await["body"], "You said: hi", "{one}");
        t.ask(Some(&id), two, "again").await;
        let m = t.done(&id).await;
        assert_eq!((m["body"].as_str(), m["model"].as_str()), (Some("You said: again"), Some(two)));
        let app = one.split("::").next().unwrap();
        t.call("free_app", json!({ "id": app })).await;
    }
    assert!(t.world.state.loaded.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_model_that_cannot_load_says_why() {
    let t = Trial::new(&["strata"]).await;
    let id = t.ask(None, "strata::broken-7b", "hi").await;
    let p = t.done(&id).await["problem"].clone();
    assert_eq!(p, json!({ "code": "load_failed", "app": "Strata", "detail": "Not enough memory for this model" }));
}

#[tokio::test]
async fn an_online_service_needs_a_good_key_and_shows_chosen_models() {
    let t = Trial::new(&[]).await;
    let connect = |key: &str| json!({ "kind": "openrouter", "name": "OpenRouter", "url": format!("{}/v1", t.world.online), "key": key });
    assert_eq!(t.code("connect", connect("sk-bad")).await, "key_refused");
    assert_eq!(t.call("sources", json!({})).await, json!([]), "nothing is saved after a refusal");

    let v = t.call("connect", connect(KEY)).await;
    let offered: Vec<&str> = v["models"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap()).collect();
    assert_eq!(offered, ["Gemma 4 31B", "GLM 5", "Steady"]);
    let gemma = &v["models"][0];
    assert_eq!((&gemma["free"], &gemma["vision"], &gemma["efforts"]), (&json!(true), &json!(true), &json!(["off", "low", "high"])));
    t.call("choose_model", json!({ "id": "openrouter", "model": gemma, "on": true })).await;
    let all = t.call("sources", json!({})).await;
    assert_eq!(names(source(&all, "openrouter")), ["Gemma 4 31B"]);
    assert!(!all.to_string().contains(KEY), "the key never reaches the screen");

    let id = t.ask(None, "openrouter::google/gemma-4-31b:free", "hi").await;
    assert_eq!(t.done(&id).await["state"], "done");
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!(t.world.state.asked.lock().unwrap().len(), 1, "no extra request to name the chat");

    t.call("disconnect", json!({ "id": "openrouter" })).await;
    assert_eq!(t.code("ask", json!({ "chatId": id, "text": "x", "model": "openrouter::google/gemma-4-31b:free", "effort": "off" })).await, "model_missing");
}

#[tokio::test]
async fn an_effort_the_model_refuses_is_left_out() {
    let t = Trial::new(&[]).await;
    t.connect_online().await;
    let v = t.call("ask", json!({ "text": "hi", "model": "openrouter::old/steady", "effort": "high" })).await;
    assert_eq!(t.done(v["chat"]["id"].as_str().unwrap()).await["body"], "You said: hi");
}

#[tokio::test]
async fn addresses_that_would_leak_are_refused() {
    let t = Trial::new(&[]).await;
    let c = |url: &str| json!({ "kind": "other", "name": "X", "url": url, "key": "k" });
    assert_eq!(t.code("connect", c("http://example.com/v1")).await, "unsafe_address");
    assert_eq!(t.code("connect", c("example.com")).await, "bad_address");
}

#[tokio::test]
async fn the_address_of_a_closed_app_is_never_given_to_another_server() {
    let world = World::new(&[]).await;
    let address = world.addresses.ollama.trim_start_matches("http://");
    assert!(tokio::net::TcpStream::connect(address).await.is_err());
    assert!(tokio::net::TcpListener::bind(address).await.is_err());
}
