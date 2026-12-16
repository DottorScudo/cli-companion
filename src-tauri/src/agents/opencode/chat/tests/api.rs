use super::super::api::Api;
use super::fake_server::{FakeServer, Recorded, Reply};
use crate::chat::PermissionDecision;
use serde_json::{json, Value};

fn api(server: &FakeServer) -> Api {
    Api::new(server.endpoint("pw"))
}

fn json_body(request: &Recorded) -> Value {
    serde_json::from_str(&request.body).expect("corpo JSON")
}

#[test]
fn a_session_is_created_and_its_id_returned() {
    let server = FakeServer::start(|_| Reply::Json(200, r#"{"id":"ses_abc","title":"x"}"#.to_string()));
    assert_eq!(api(&server).create_session().as_deref(), Ok("ses_abc"));
    assert_eq!(server.requests_to("POST", "/api/session").len(), 1);
}

#[test]
fn a_session_id_that_is_not_safe_for_a_path_is_refused() {
    let server = FakeServer::start(|_| Reply::Json(200, r#"{"id":"../../etc"}"#.to_string()));
    assert!(api(&server).create_session().is_err());
}

#[test]
fn a_rejected_request_says_what_failed_and_the_status() {
    let server = FakeServer::start(|_| Reply::Json(500, "{}".to_string()));
    let error = api(&server).create_session().unwrap_err();
    assert!(error.contains("creazione della sessione") && error.contains("500"), "{error}");
}

#[test]
fn the_history_of_an_unknown_session_is_empty_and_ids_are_checked() {
    let server = FakeServer::start(|_| Reply::Json(404, "{}".to_string()));
    assert_eq!(api(&server).messages("ses_none"), Ok(Value::Null));
    assert!(api(&server).messages("ses/../x").is_err());
    assert!(api(&server).messages("").is_err());
    assert_eq!(server.requests().len(), 1);
}

#[test]
fn the_history_is_read_from_the_message_route() {
    let server = FakeServer::start(|_| Reply::Json(200, r#"[{"id":"m1"}]"#.to_string()));
    assert_eq!(api(&server).messages("ses_1"), Ok(json!([{ "id": "m1" }])));
    assert_eq!(server.requests()[0].path, "/api/session/ses_1/message");
}

#[test]
fn a_prompt_goes_to_the_prompt_route_with_the_text() {
    let server = FakeServer::start(|_| Reply::Json(200, "{}".to_string()));
    api(&server).prompt("ses_1", "ciao \"mondo\"\nsecondo").unwrap();
    let sent = server.requests_to("POST", "/api/session/ses_1/prompt");
    assert_eq!(sent.len(), 1);
    assert_eq!(json_body(&sent[0]), json!({ "text": "ciao \"mondo\"\nsecondo" }));
}

#[test]
fn a_prompt_tries_the_next_body_shape_when_the_server_rejects_the_body_and_remembers_the_one_that_works() {
    let server = FakeServer::start(|request| {
        let accepted = json_body(request).get("parts").is_some();
        Reply::Json(if accepted { 202 } else { 422 }, "{}".to_string())
    });
    let api = api(&server);
    api.prompt("ses_1", "uno").unwrap();
    assert_eq!(server.requests().len(), 3, "due rifiuti e un invio riuscito");
    api.prompt("ses_1", "due").unwrap();
    assert_eq!(server.requests().len(), 4, "la forma che funziona si ricorda");
    let last = server.requests().pop().unwrap();
    assert_eq!(json_body(&last), json!({ "parts": [{ "type": "text", "text": "due" }] }));
}

#[test]
fn a_prompt_that_fails_for_another_reason_is_not_retried() {
    let server = FakeServer::start(|_| Reply::Json(500, "{}".to_string()));
    let error = api(&server).prompt("ses_1", "uno").unwrap_err();
    assert!(error.contains("invio del messaggio") && error.contains("500"), "{error}");
    assert_eq!(server.requests().len(), 1);
}

#[test]
fn an_interrupt_posts_to_the_interrupt_route() {
    let server = FakeServer::start(|_| Reply::Json(200, "{}".to_string()));
    api(&server).interrupt("ses_1").unwrap();
    assert_eq!(server.requests_to("POST", "/api/session/ses_1/interrupt").len(), 1);
}

#[test]
fn a_permission_reply_carries_the_decision_in_the_server_vocabulary() {
    let server = FakeServer::start(|_| Reply::Json(200, "{}".to_string()));
    let api = api(&server);
    for (decision, word) in [
        (PermissionDecision::Once, "once"),
        (PermissionDecision::Always, "always"),
        (PermissionDecision::Reject, "reject"),
    ] {
        api.reply_permission("ses_1", "per_9", decision).unwrap();
        let sent = server.requests_to("POST", "/api/session/ses_1/permission/per_9/reply");
        assert_eq!(json_body(sent.last().unwrap()), json!({ "decision": word }));
    }
    assert!(api.reply_permission("ses_1", "per/../9", PermissionDecision::Once).is_err());
    assert_eq!(server.requests().len(), 3, "un id non valido non parte nemmeno");
}

#[test]
fn ping_accepts_any_answer_except_refused_credentials() {
    let alive = FakeServer::start(|_| Reply::Json(404, "{}".to_string()));
    assert_eq!(api(&alive).ping(), Ok(()));
    let refused = FakeServer::start(|_| Reply::Json(401, "{}".to_string()));
    assert!(api(&refused).ping().is_err());
}
