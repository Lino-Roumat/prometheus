//! Threads that share out their own work: how deep it goes, and how it is stopped and comes back.

mod common;
use common::game::*;
use common::*;
use serde_json::{json, Value};
use std::time::Duration;

#[tokio::test(flavor = "multi_thread")]
async fn a_thread_shares_out_its_own_job() {
    let g = Game::new().await;
    let scenes = give(&[("Storm", "Write this: Waves hit the tower."), ("Letter", "Write this: A letter is found.")]);
    let main = g.share(&[("Act one", &scenes), ("Act two", "Write this: The end.")], json!({ "yes": true })).await;
    g.t.done(&main).await;
    let one = g.id("Act one").await;
    // the person is asked again, for each list
    let m = g.t.until(&one, |m, _| asking(m).is_some()).await;
    assert_eq!(asking(&m).unwrap()["shown"]["threads"][0]["name"], "Storm");
    g.t.done(&g.id("Act two").await).await;
    assert_eq!(g.chats().await.len(), 3);
    g.answer(&one, json!({ "yes": true })).await;
    g.t.until(&one, |m, _| m["state"] == "done").await;

    // the thread puts its scenes together, and only then the main chat hears of it, once
    let all = g.answered(&main, 2).await;
    let act = g.t.chat(&one).await["messages"].as_array().unwrap().clone();
    assert_eq!((act.len(), &act[2]["writtenBy"], act[2]["brings"].as_array().unwrap().len()), (4, &json!("results"), 2));
    let read = act[3]["body"].as_str().unwrap();
    assert!(read.contains("Waves hit the tower.") && read.contains("Now finish the job this thread was given") && read.contains("[The threads you started now: \"Storm\" (done)"), "{read}");
    assert_eq!(all[2]["brings"][0], json!({ "thread": one, "name": "Act one", "answer": act[3]["id"] }));
    assert!(all[3]["body"].as_str().unwrap().contains("Now answer what I asked for before"));
    let storm = g.thread("Storm").await;
    assert_eq!((&storm["parent"], &g.thread("Act one").await["waits"]), (&json!(one), &json!(false)));
    // the scene also hears what the person said in the main chat
    let told = g.t.world.state.questions("strata").iter().map(|q| q["messages"].to_string()).find(|q| q.contains("Waves hit the tower.") && q.contains("This chat is a thread")).unwrap();
    assert!(told.contains("<said>"), "{told}");
}

#[tokio::test(flavor = "multi_thread")]
async fn sharing_out_ends_three_levels_down() {
    let g = Game::new().await;
    let third = give(&[("Four", "Write this: Too deep.")]);
    let second = give(&[("Three", &third)]);
    let main = g.share(&[("One", &give(&[("Two", &second)]))], json!({ "yes": true })).await;
    for name in ["One", "Two"] {
        g.t.until(&main, |m, _| m["state"] == "done").await;
        g.answer(&g.id(name).await, json!({ "yes": true })).await;
    }
    let all = g.answered(&main, 2).await;
    assert!(all[2]["brings"][0]["answer"].is_string());
    let m = g.t.chat(&g.id("Three").await).await["messages"][1].clone();
    assert_eq!((&m["steps"][0]["state"], g.chats().await.len()), (&json!("failed"), 4));
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_and_going_on_reach_every_level() {
    let g = Game::new().await;
    let main = g.share(&[("Act one", &give(&[("Storm", "slowly"), ("Letter", "slowly")]))], json!({ "yes": true })).await;
    let one = g.id("Act one").await;
    g.answer(&one, json!({ "yes": true })).await;
    g.t.until(&one, |m, _| m["state"] == "done").await;
    assert_eq!(g.thread("Act one").await["waits"], true);
    g.t.call("stop_threads", json!({ "id": main })).await;
    for name in ["Storm", "Letter"] {
        assert_eq!(g.t.done(&g.id(name).await).await["state"], "stopped");
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!((g.t.chat(&one).await["messages"].as_array().unwrap().len(), g.t.chat(&main).await["messages"].as_array().unwrap().len()), (2, 2));

    g.t.call("resume_threads", json!({ "id": main })).await;
    let all = g.answered(&main, 2).await;
    assert!(all[2]["brings"][0]["answer"].is_string());
    assert_eq!(g.t.chat(&one).await["messages"][2]["brings"].as_array().unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thread_says_so_when_all_of_its_own_failed() {
    let g = Game::new().await;
    let main = g.share(&[("Act one", &give(&[("Storm", "break")]))], json!({ "yes": true })).await;
    let one = g.id("Act one").await;
    g.answer(&one, json!({ "yes": true })).await;
    let all = g.answered(&main, 2).await;
    assert_eq!(all[2]["brings"][0]["name"], "Act one");
    let act = g.t.chat(&one).await["messages"].as_array().unwrap().clone();
    assert_eq!((act.len(), &act[2]["brings"][0]["answer"]), (4, &Value::Null));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_deleted_thread_gave_out_goes_one_level_up() {
    let g = Game::new().await;
    let main = g.share(&[("Act one", &give(&[("Storm", "slowly")]))], json!({ "yes": true })).await;
    let one = g.id("Act one").await;
    g.answer(&one, json!({ "yes": true })).await;
    g.t.until(&one, |m, _| m["state"] == "done").await;
    g.t.call("delete_chat", json!({ "id": one })).await;
    assert_eq!(g.thread("Storm").await["parent"], json!(main));
    let all = g.answered(&main, 2).await;
    assert_eq!(all[2]["brings"][0]["name"], "Storm");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thread_the_person_began_shares_out_work_too() {
    let g = Game::new().await;
    let own = g.with(QWEN, false, &give(&[("Storm", "Write this: Waves.")])).await;
    g.answer(&own, json!({ "yes": true })).await;
    let all = g.answered(&own, 2).await;
    assert_eq!(all[2]["brings"][0]["name"], "Storm");
    // here the person asked, so the answer is for them
    assert!(all[3]["body"].as_str().unwrap().contains("Now answer what I asked for before"));
}
