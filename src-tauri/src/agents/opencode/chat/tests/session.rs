use super::super::server::TabServer;
use super::super::session::OpenCodeChat;
use super::fake_server::{FakeServer, Recorded, Reply};
use super::kinds;
use crate::agents::{ChatSession, ChatSink};
use crate::chat::{ChatCommand, ChatEvent, ChatItem, PermissionDecision};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const TURN: &str = include_str!("fixtures/turn.sse");
const HISTORY: &str = r#"[
    { "id": "msg_a", "role": "assistant", "time": { "created": 2 }, "parts": [{ "type": "text", "id": "p1", "text": "ciao" }] },
    { "id": "msg_u", "role": "user", "time": { "created": 1 }, "text": "salve" }
]"#;

type Events = Arc<Mutex<Vec<ChatEvent>>>;

fn collecting_sink() -> (ChatSink, Events) {
    let events: Events = Arc::default();
    let sink = {
        let events = Arc::clone(&events);
        ChatSink::new(move |event| events.lock().unwrap().push(event))
    };
    (sink, events)
}

/// Aspetta (al massimo 10 s) che gli eventi ricevuti soddisfino `condition` e li restituisce.
fn wait_until(events: &Events, condition: impl Fn(&[ChatEvent]) -> bool) -> Vec<ChatEvent> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let seen = events.lock().unwrap().clone();
        if condition(&seen) {
            return seen;
        }
        assert!(Instant::now() < deadline, "evento atteso non arrivato: {seen:?}");
        thread::sleep(Duration::from_millis(20));
    }
}

/// Le rotte della sessione `ses_1`; `stream(n)` risponde all'n-esima connessione agli eventi.
fn routes(stream: impl Fn(usize) -> Reply + Send + Sync + 'static) -> impl Fn(&Recorded) -> Reply + Send + Sync {
    let connections = AtomicUsize::new(0);
    move |request| match request.path.as_str() {
        "/api/event" => stream(connections.fetch_add(1, Ordering::SeqCst)),
        "/api/session/ses_1/message" => Reply::Json(200, HISTORY.to_string()),
        "/api/session/ses_1/prompt" if request.body.contains("rifiutato") => Reply::Json(500, "{}".to_string()),
        "/api/session/ses_1/prompt" | "/api/session/ses_1/interrupt" | "/api/session/ses_1/permission/per_1/reply" => {
            Reply::Json(200, "{}".to_string())
        }
        _ => Reply::Json(404, "{}".to_string()),
    }
}

fn delta(text: &str) -> String {
    format!("data: {{\"type\":\"session.text.delta\",\"data\":{{\"sessionID\":\"ses_1\",\"delta\":\"{text}\"}}}}\n\n")
}

fn start(fake: &FakeServer) -> (OpenCodeChat, Events, Arc<TabServer>) {
    let (sink, events) = collecting_sink();
    let server = TabServer::external(fake.endpoint("pw"));
    let chat = OpenCodeChat::start(Arc::clone(&server), "ses_1".to_string(), sink);
    (chat, events, server)
}

#[test]
fn the_snapshot_is_the_history_and_the_live_events_follow_without_a_second_snapshot() {
    let fake = FakeServer::start(routes(|_| Reply::EventsThenHold(vec![TURN.to_string()])));
    let (chat, events, _server) = start(&fake);
    assert_eq!(kinds(&chat.snapshot().unwrap()), ["user", "assistant"]);

    let seen = wait_until(&events, |seen| {
        seen.iter().any(|event| matches!(event, ChatEvent::Upsert { item: ChatItem::TurnEnd { .. } }))
    });
    assert!(!seen.iter().any(|event| matches!(event, ChatEvent::Snapshot { .. })), "{seen:?}");
    assert!(seen.iter().any(|event| matches!(event, ChatEvent::Upsert { item: ChatItem::Tool { .. } })));
    // Dopo gli eventi la conversazione ha la storia piu' il turno.
    assert_eq!(kinds(&chat.snapshot().unwrap()), ["user", "assistant", "reasoning", "tool", "assistant", "turn-end"]);
    chat.close();
    assert!(fake.requests_to("GET", "/api/event")[0].authorization.starts_with("Basic "));
}

#[test]
fn a_lost_stream_reconnects_and_resends_the_history_as_a_snapshot() {
    let fake = FakeServer::start(routes(|attempt| match attempt {
        0 => Reply::Events(vec![delta("uno")]),
        _ => Reply::EventsThenHold(vec![delta("due")]),
    }));
    let (chat, events, _server) = start(&fake);
    chat.snapshot().unwrap();

    let seen = wait_until(&events, |seen| {
        let snapshot = seen.iter().position(|event| matches!(event, ChatEvent::Snapshot { .. }));
        snapshot.is_some_and(|at| {
            seen[at..].iter().any(
                |event| matches!(event, ChatEvent::Upsert { item: ChatItem::Assistant { text, .. } } if text == "due"),
            )
        })
    });
    let at = seen.iter().position(|event| matches!(event, ChatEvent::Snapshot { .. })).unwrap();
    let ChatEvent::Snapshot { items } = &seen[at] else { unreachable!() };
    assert_eq!(kinds(items), ["user", "assistant"], "la storia rimpiazza cio' che l'hub aveva");
    chat.close();
}

#[test]
fn a_first_connection_that_fails_is_reported_by_the_snapshot() {
    let fake = FakeServer::start(|_| Reply::Json(500, "{}".to_string()));
    let (chat, _events, _server) = start(&fake);
    let error = chat.snapshot().unwrap_err();
    assert!(error.contains("500"), "{error}");
}

#[test]
fn when_the_server_is_gone_the_chat_says_so_and_stops() {
    let fake = FakeServer::start(routes(|_| Reply::Events(vec![delta("ultimo")])));
    let (sink, events) = collecting_sink();
    let server = TabServer::external(fake.endpoint("pw"));
    server.stop();
    let chat = OpenCodeChat::start(server, "ses_1".to_string(), sink);
    chat.snapshot().unwrap();
    let seen = wait_until(&events, |seen| seen.iter().any(|event| matches!(event, ChatEvent::Closed { .. })));
    assert!(matches!(seen.last(), Some(ChatEvent::Closed { reason: Some(r) }) if r.contains("fermato")), "{seen:?}");
    let connections = fake.requests_to("GET", "/api/event").len();
    thread::sleep(Duration::from_millis(900));
    assert_eq!(fake.requests_to("GET", "/api/event").len(), connections, "non si riconnette a un server finito");
}

#[test]
fn a_message_shows_up_at_once_and_reaches_the_server() {
    let fake = FakeServer::start(routes(|_| Reply::EventsThenHold(vec![])));
    let (chat, events, _server) = start(&fake);
    chat.snapshot().unwrap();
    chat.send(ChatCommand::Send { text: "fai una cosa".to_string() }).unwrap();

    let sent = fake.requests_to("POST", "/api/session/ses_1/prompt");
    assert_eq!(sent.len(), 1);
    assert!(sent[0].body.contains("fai una cosa"), "{}", sent[0].body);
    let seen = events.lock().unwrap().clone();
    assert!(
        matches!(&seen[..], [ChatEvent::Upsert { item: ChatItem::User { id, text, .. } }] if id.starts_with("user:local:") && text == "fai una cosa")
    );
    chat.close();
}

#[test]
fn a_message_the_server_refuses_is_taken_back() {
    let fake = FakeServer::start(routes(|_| Reply::EventsThenHold(vec![])));
    let (chat, events, _server) = start(&fake);
    chat.snapshot().unwrap();
    let error = chat.send(ChatCommand::Send { text: "rifiutato".to_string() }).unwrap_err();
    assert!(error.contains("500"), "{error}");
    let seen = events.lock().unwrap().clone();
    assert!(matches!(&seen[..], [ChatEvent::Upsert { .. }, ChatEvent::Remove { .. }]), "{seen:?}");
    chat.close();
}

#[test]
fn interrupt_and_permission_replies_reach_the_server() {
    let fake = FakeServer::start(routes(|_| Reply::EventsThenHold(vec![])));
    let (chat, _events, _server) = start(&fake);
    chat.snapshot().unwrap();
    chat.send(ChatCommand::Interrupt).unwrap();
    assert_eq!(fake.requests_to("POST", "/api/session/ses_1/interrupt").len(), 1);

    chat.send(ChatCommand::ReplyPermission {
        id: "permission:per_1".to_string(),
        decision: PermissionDecision::Always,
    })
    .unwrap();
    let replies = fake.requests_to("POST", "/api/session/ses_1/permission/per_1/reply");
    assert_eq!(replies.len(), 1);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&replies[0].body).unwrap(),
        serde_json::json!({ "decision": "always" })
    );

    let foreign =
        chat.send(ChatCommand::ReplyPermission { id: "hook:1".to_string(), decision: PermissionDecision::Once });
    assert!(foreign.is_err());
    chat.close();
}

/// Le rotte di `routes`, ma la storia si legge bene solo la prima volta; poi non e' piu' JSON.
fn history_that_breaks(
    stream: impl Fn(usize) -> Reply + Send + Sync + 'static,
) -> impl Fn(&Recorded) -> Reply + Send + Sync {
    let base = routes(stream);
    let reads = AtomicUsize::new(0);
    move |request| {
        if request.path == "/api/session/ses_1/message" && reads.fetch_add(1, Ordering::SeqCst) > 0 {
            return Reply::Json(200, "<html>non e' json</html>".to_string());
        }
        base(request)
    }
}

#[test]
fn an_unreadable_history_on_reconnection_does_not_wipe_the_conversation_and_does_not_retry_forever() {
    let fake = FakeServer::start(history_that_breaks(|_| Reply::Events(vec![delta("uno")])));
    let (chat, events, _server) = start(&fake);
    assert_eq!(kinds(&chat.snapshot().unwrap()), ["user", "assistant"]);

    let seen = wait_until(&events, |seen| seen.iter().any(|event| matches!(event, ChatEvent::Closed { .. })));
    assert!(
        matches!(seen.last(), Some(ChatEvent::Closed { reason: Some(r) }) if r.contains("ricollegarsi")),
        "{seen:?}"
    );
    assert!(!seen.iter().any(|event| matches!(event, ChatEvent::Snapshot { .. })), "la storia non si azzera: {seen:?}");
    assert_eq!(kinds(&chat.snapshot().unwrap()).first(), Some(&"user"), "la conversazione resta");
    let reads = fake.requests_to("GET", "/api/session/ses_1/message").len();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(fake.requests_to("GET", "/api/session/ses_1/message").len(), reads, "poi non riprova");
}

#[test]
fn a_permission_asked_before_the_chat_connected_is_shown() {
    let base = routes(|_| Reply::EventsThenHold(vec![]));
    let fake = FakeServer::start(move |request| {
        if request.path == "/api/session/ses_1/permission" {
            let open = r#"[{"id":"per_7","sessionID":"ses_1","action":"shell","resources":["echo hi"]}]"#;
            return Reply::Json(200, open.to_string());
        }
        base(request)
    });
    let (chat, _events, _server) = start(&fake);
    let items = chat.snapshot().unwrap();
    assert_eq!(kinds(&items), ["user", "assistant", "permission"]);
    assert!(matches!(&items[2], ChatItem::Permission { id, .. } if id == "permission:per_7"), "{items:?}");
    chat.close();
}

#[test]
fn a_chat_still_works_when_the_permission_list_cannot_be_read() {
    let fake = FakeServer::start(routes(|_| Reply::EventsThenHold(vec![])));
    let (chat, _events, _server) = start(&fake);
    assert_eq!(kinds(&chat.snapshot().unwrap()), ["user", "assistant"]);
    chat.close();
}
