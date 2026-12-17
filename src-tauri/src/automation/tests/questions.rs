//! `ask_user`: il tool (ruoli, validazione), la macchina a stati del worker che
//! aspetta la risposta, la chiusura della domanda quando l'utente risponde nel
//! terminale e le istruzioni. `ask_user` e' sempre attivo (dalla 0.32).

use super::plan::started_plan;
use super::review::reviewer;
use super::*;
use crate::board::texts::{ASK_WITH_TOOL, PLANNER_ASK_USER};
use crate::board::{OPTIONS_MAX, OPTION_MAX, QUESTION_MAX};

/// Un worker che ha letto il task.
fn asker() -> (AutomationState, FakeHost, String) {
    let (st, h, w) = running(DeliveryMode::Commit, false);
    call(&st, &h, &w, "get_task", json!({})).unwrap();
    (st, h, w)
}

fn ask(st: &AutomationState, h: &FakeHost, w: &str, text: &str) -> Result<Value, String> {
    call(st, h, w, "ask_user", json!({ "question": text }))
}

fn status_of(st: &AutomationState, h: &FakeHost) -> Value {
    task(st, h, "a")["worker_status"].clone()
}

/// Il worker fa una domanda e chiude il turno: ora aspetta la risposta.
fn waiting() -> (AutomationState, FakeHost, String) {
    let (st, h, w) = asker();
    ask(&st, &h, &w, "Which db?").unwrap();
    assert_eq!(stop(&st, &h, &w, Some(false), None), None);
    assert_eq!(status_of(&st, &h), "awaiting_answer");
    (st, h, w)
}

fn kinds(h: &FakeHost) -> Vec<&'static str> {
    h.notices().iter().map(|n| n.kind).collect()
}

#[test]
fn whoami_no_longer_reports_a_hub_switch() {
    let (st, h, w) = running(DeliveryMode::Commit, false);
    for session in [INTAKE, &w] {
        assert!(call(&st, &h, session, "whoami", json!({})).unwrap().get("hub").is_none());
    }
}

/// Il flusso completo: il worker chiede, il task porta la domanda e il worker
/// aspetta; l'utente risponde nel terminale del worker e la domanda si chiude.
#[test]
fn a_question_waits_for_the_user_and_the_answer_in_the_terminal_closes_it() {
    let (st, h, w) = asker();
    let reply = ask(&st, &h, &w, "Which db?").unwrap();
    assert_eq!(reply["question_id"], "q-1-1");
    assert_eq!(stop(&st, &h, &w, Some(false), None), None, "the turn ends without being blocked");
    let t = task(&st, &h, "a");
    assert_eq!(t["question"]["text"], "Which db?");
    assert_eq!(t["worker_status"], "awaiting_answer");

    // Invio nel terminale del worker (`pty_write` -> `automation::user_input`).
    st.run(&h, |r| r.user_input(&w, now_millis()));
    let t = task(&st, &h, "a");
    assert!(t.get("question").is_none(), "the question is closed");
    assert!(t["questions"][0]["answered_at"].is_i64() && t["questions"][0].get("answer").is_none());
    assert_eq!(t["worker_status"], "running");
}

#[test]
fn only_the_worker_and_the_planner_may_ask() {
    let (st, h, w) = asker();
    let e = ask(&st, &h, INTAKE, "q").unwrap_err();
    assert!(e.contains("reserved for automated sessions"), "{e}");
    let (rst, rh, r) = reviewer(DeliveryMode::Commit, false);
    let e = ask(&rst, &rh, &r, "q").unwrap_err();
    assert!(e.contains("not available to automated sessions"), "{e}");
    assert!(ask(&st, &h, &w, "q").is_ok());
    let ph = FakeHost::with_delivery(DeliveryMode::Commit, false);
    let pst = AutomationState::default();
    let (_, p) = started_plan(&pst, &ph);
    call(&pst, &ph, &p, "get_task", json!({})).unwrap();
    let reply = ask(&pst, &ph, &p, "Which theme?").unwrap();
    assert_eq!(reply["question_id"], "q-1-1");
}

#[test]
fn the_reply_names_the_question_and_tells_the_worker_to_end_the_turn() {
    let (st, h, w) = asker();
    let reply = call(&st, &h, &w, "ask_user", json!({ "question": " Which db? ", "options": ["Postgres", "SQLite"] }));
    assert_eq!(reply.unwrap(), json!({ "question_id": "q-1-1", "message": ASK_USER_SENT }));
    let t = task(&st, &h, "a");
    assert_eq!(t["question"]["text"], "Which db?");
    assert_eq!(t["question"]["options"], json!(["Postgres", "SQLite"]));
    assert_eq!(t["attention"], false);
    assert_eq!(t["worker_status"], "running", "the worker keeps working until it ends the turn");
    assert!(h.notices().is_empty(), "no notification when the question is asked");
}

#[test]
fn a_bad_question_is_rejected_and_nothing_is_recorded() {
    let (st, h, w) = asker();
    let long_option = "x".repeat(OPTION_MAX + 1);
    let many: Vec<String> = (0..=OPTIONS_MAX).map(|i| format!("o{i}")).collect();
    let cases = [
        (json!({}), "question is missing"),
        (json!({ "question": "  " }), "question is missing"),
        (json!({ "question": "x".repeat(QUESTION_MAX + 1) }), "too long"),
        (json!({ "question": "q", "options": many }), "too many options"),
        (json!({ "question": "q", "options": [long_option] }), "too long"),
        (json!({ "question": "q", "options": ["a\nb"] }), "single line"),
        (json!({ "question": "q", "options": ["a", "a"] }), "duplicate option"),
    ];
    for (params, needle) in cases {
        let e = call(&st, &h, &w, "ask_user", params.clone()).unwrap_err();
        assert!(e.contains(needle), "{params}: {e}");
    }
    assert!(task(&st, &h, "a")["questions"].is_null());
}

#[test]
fn a_second_question_is_refused_while_the_first_waits() {
    let (st, h, w) = asker();
    ask(&st, &h, &w, "first").unwrap();
    let e = ask(&st, &h, &w, "second").unwrap_err();
    assert!(e.starts_with("a question is already waiting for the user's answer"), "{e}");
    assert_eq!(task(&st, &h, "a")["questions"].as_array().unwrap().len(), 1);
}

#[test]
fn a_question_ends_the_turn_without_blocking_the_stop_and_notifies_the_user() {
    let (st, h, w) = asker();
    ask(&st, &h, &w, "Which db?").unwrap();
    // Neanche con lo Stop hook gia' sollecitato il worker e' abbandonato: aspetta la risposta.
    assert_eq!(stop(&st, &h, &w, Some(true), None), None);
    assert_eq!(status_of(&st, &h), "awaiting_answer");
    assert_eq!(task(&st, &h, "a")["attention"], false);
    let notices = h.notices();
    assert_eq!(kinds(&h), ["question"]);
    assert_eq!(notices[0].body, "Task a ha una domanda");
    assert_eq!(notices[0].tab_id.as_deref(), Some(w.as_str()));
    // Un secondo Stop non notifica di nuovo.
    assert_eq!(stop(&st, &h, &w, Some(false), None), None);
    assert_eq!(kinds(&h), ["question"]);
}

#[test]
fn a_stop_without_a_question_is_still_blocked() {
    let (st, h, w) = asker();
    assert!(stop(&st, &h, &w, Some(false), None).is_some());
    assert_eq!(status_of(&st, &h), "running");
}

#[test]
fn the_worker_can_ask_again_after_the_answer() {
    let (st, h, w) = waiting();
    st.run(&h, |r| r.user_input(&w, 2));
    let reply = ask(&st, &h, &w, "And the port?").unwrap();
    assert_eq!(reply["question_id"], "q-1-2");
    assert_eq!(stop(&st, &h, &w, Some(false), None), None);
    assert_eq!(status_of(&st, &h), "awaiting_answer");
    assert_eq!(kinds(&h), ["question", "question"]);
}

#[test]
fn the_user_answering_in_the_terminal_closes_the_question_without_text() {
    let (st, h, w) = waiting();
    st.run(&h, |r| r.user_input(&w, 2));
    let t = task(&st, &h, "a");
    assert_eq!(t["worker_status"], "running");
    assert!(t.get("question").is_none());
    assert!(t["questions"][0]["answered_at"].is_i64() && t["questions"][0].get("answer").is_none());
}

#[test]
fn enter_on_a_permission_prompt_does_not_close_the_question() {
    let (st, h, w) = asker();
    ask(&st, &h, &w, "Which db?").unwrap();
    hook(&st, &h, &w, "needs-input");
    st.run(&h, |r| r.user_input(&w, 2));
    let t = task(&st, &h, "a");
    assert_eq!(t["worker_status"], "running", "the permission was approved");
    assert!(t["question"].is_object(), "the question still waits");
    // Chiuso il turno, il worker torna ad aspettare la risposta.
    assert_eq!(stop(&st, &h, &w, Some(false), None), None);
    assert_eq!(status_of(&st, &h), "awaiting_answer");
}

#[test]
fn a_permission_prompt_wins_over_the_wait_for_the_answer() {
    let (st, h, w) = waiting();
    hook(&st, &h, &w, "needs-input");
    assert_eq!(status_of(&st, &h), "needs_input");
    assert_eq!(kinds(&h), ["question", "attention"]);
}

#[test]
fn the_ask_user_instructions_reach_the_worker_and_the_planner_but_never_the_reviewer() {
    let (st, h, w) = running(DeliveryMode::Commit, false);
    let instr = |st: &AutomationState, h: &FakeHost, s: &str| {
        call(st, h, s, "get_task", json!({})).unwrap()["instructions"].as_str().unwrap().to_string()
    };
    let worker = instr(&st, &h, &w);
    assert!(worker.contains(ASK_WITH_TOOL) && !worker.contains("ask the question in plain text"));

    let ph = FakeHost::with_delivery(DeliveryMode::Commit, false);
    let pst = AutomationState::default();
    let (_, p) = started_plan(&pst, &ph);
    assert!(instr(&pst, &ph, &p).contains(PLANNER_ASK_USER.trim_end()));

    let (rst, rh, r) = reviewer(DeliveryMode::Commit, false);
    assert!(!instr(&rst, &rh, &r).contains("ask_user"));
}
