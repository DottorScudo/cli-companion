use super::super::rpc::{Incoming, Rpc, RpcError};
use super::fake_server::{wait_until, FakeCodex};
use serde_json::{json, Value};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SHORT: Duration = Duration::from_millis(300);
const LONG: Duration = Duration::from_secs(5);

fn connect(fake: &FakeCodex) -> (Arc<Rpc>, Receiver<Incoming>) {
    Rpc::connect(&fake.endpoint(), None).expect("connessione")
}

#[test]
fn each_call_gets_its_own_answer_even_when_they_come_out_of_order() {
    let held: Mutex<Option<Value>> = Mutex::new(None);
    let fake = FakeCodex::start("tok", move |message, peer| match message["method"].as_str() {
        Some("first") => *held.lock().unwrap() = Some(message.clone()),
        Some("second") => {
            peer.reply(message, json!("due"));
            if let Some(first) = held.lock().unwrap().take() {
                peer.reply(&first, json!("uno"));
            }
        }
        _ => {}
    });
    let (rpc, _incoming) = connect(&fake);
    let waiting = {
        let rpc = Arc::clone(&rpc);
        std::thread::spawn(move || rpc.call("first", Value::Null, LONG))
    };
    wait_until("la prima richiesta", || !fake.requests_to("first").is_empty());
    assert_eq!(rpc.call("second", Value::Null, LONG), Ok(json!("due")));
    assert_eq!(waiting.join().expect("thread"), Ok(json!("uno")));
}

#[test]
fn requests_carry_no_jsonrpc_field_and_no_null_params() {
    let fake = FakeCodex::start("tok", |message, peer| peer.reply(message, json!({})));
    let (rpc, _incoming) = connect(&fake);
    rpc.call("windowsSandbox/readiness", Value::Null, LONG).expect("risposta");
    rpc.call("thread/read", json!({ "threadId": "t" }), LONG).expect("risposta");
    rpc.notify("initialized").expect("notifica");
    wait_until("la notifica", || !fake.requests_to("initialized").is_empty());
    let received = fake.received();
    let readiness = received.iter().find(|m| m["method"] == "windowsSandbox/readiness").expect("richiesta");
    assert!(readiness.get("params").is_none() && readiness.get("jsonrpc").is_none(), "{readiness}");
    let read = received.iter().find(|m| m["method"] == "thread/read").expect("richiesta");
    assert_eq!(read["params"], json!({ "threadId": "t" }));
    let initialized = received.iter().find(|m| m["method"] == "initialized").expect("notifica");
    assert!(initialized.get("id").is_none(), "{initialized}");
}

#[test]
fn a_remote_error_keeps_its_code_and_message() {
    let fake = FakeCodex::start("tok", |message, peer| peer.fail(message, "no rollout found for thread id t1"));
    let (rpc, _incoming) = connect(&fake);
    let error = rpc.call("thread/resume", json!({}), LONG).unwrap_err();
    assert_eq!(error, RpcError::Remote { code: -32600, message: "no rollout found for thread id t1".to_string() });
    assert!(error.is_remote_with("no rollout found") && !error.is_remote_with("altro"));
    assert_eq!(error.to_string(), "no rollout found for thread id t1");
}

#[test]
fn notifications_and_requests_of_the_server_arrive_on_the_channel_and_requests_can_be_answered() {
    let fake = FakeCodex::start("tok", |message, peer| {
        if message["method"] == "go" {
            peer.notify("turn/started", json!({ "threadId": "t" }));
            peer.ask(7, "item/commandExecution/requestApproval", json!({ "itemId": "c" }));
        }
    });
    let (rpc, incoming) = connect(&fake);
    rpc.notify("go").expect("notifica");
    assert_eq!(
        incoming.recv_timeout(LONG),
        Ok(Incoming::Notification { method: "turn/started".to_string(), params: json!({ "threadId": "t" }) })
    );
    let Ok(Incoming::Request { id, method, params }) = incoming.recv_timeout(LONG) else {
        panic!("manca la richiesta")
    };
    assert_eq!((id.clone(), method.as_str()), (json!(7), "item/commandExecution/requestApproval"));
    assert_eq!(params, json!({ "itemId": "c" }));
    rpc.respond(&id, json!({ "decision": "accept" })).expect("risposta");
    wait_until("la risposta", || !fake.responses().is_empty());
    assert_eq!(fake.responses()[0], json!({ "id": 7, "result": { "decision": "accept" } }));
}

#[test]
fn a_call_without_an_answer_times_out_and_a_late_answer_is_harmless() {
    let fake = FakeCodex::start("tok", |_, _| {});
    let (rpc, _incoming) = connect(&fake);
    assert_eq!(rpc.call("mute", Value::Null, SHORT), Err(RpcError::Timeout));
    // La connessione resta buona.
    assert!(rpc.closed_reason().is_none());
}

#[test]
fn closing_the_connection_fails_the_waiting_calls_and_says_why() {
    let fake = FakeCodex::start("tok", |_, _| {});
    let (rpc, incoming) = connect(&fake);
    let waiting = {
        let rpc = Arc::clone(&rpc);
        std::thread::spawn(move || rpc.call("hang", Value::Null, LONG))
    };
    wait_until("la richiesta", || !fake.requests_to("hang").is_empty());
    fake.drop_connections();
    assert!(matches!(waiting.join().expect("thread"), Err(RpcError::Closed(_))));
    assert!(matches!(incoming.recv_timeout(LONG), Ok(Incoming::Closed(reason)) if !reason.is_empty()));
    assert!(rpc.closed_reason().is_some());
    // Dopo la fine ogni richiesta fallisce subito.
    assert!(matches!(rpc.call("altro", Value::Null, LONG), Err(RpcError::Closed(_))));
}

#[test]
fn closing_from_our_side_ends_the_connection() {
    let fake = FakeCodex::start("tok", |_, _| {});
    let (rpc, incoming) = connect(&fake);
    rpc.close();
    assert!(matches!(incoming.recv_timeout(LONG), Ok(Incoming::Closed(_))));
}

#[test]
fn every_received_message_is_recorded_when_asked() {
    let fake = FakeCodex::start("tok", |message, peer| {
        if message["method"] == "go" {
            peer.notify("warning", json!({ "message": "una riga" }));
        }
    });
    let log = std::env::temp_dir().join(format!("cc-codex-rpc-{}.log", std::process::id()));
    let _ = std::fs::remove_file(&log);
    let (rpc, incoming) = Rpc::connect(&fake.endpoint(), Some(log.clone())).expect("connessione");
    rpc.notify("go").expect("notifica");
    assert!(matches!(incoming.recv_timeout(LONG), Ok(Incoming::Notification { .. })));
    let recorded = std::fs::read_to_string(&log).expect("registrazione");
    let _ = std::fs::remove_file(&log);
    assert_eq!(recorded.trim(), r#"{"method":"warning","params":{"message":"una riga"}}"#);
}
