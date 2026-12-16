//! Lo stand-by dai comandi della UI: un task trattenuto non parte, rilasciato
//! torna in fondo alla coda e parte quando tocca a lui; "Riprova in stand-by"
//! e i dipendenti che lo aspettano.

use super::*;
use crate::board::TaskAction;

/// Commit sul posto: un solo task in corso per repository.
fn serial() -> (AutomationState, FakeHost) {
    (AutomationState::default(), FakeHost::with_delivery(DeliveryMode::Commit, false))
}

fn status_of(st: &AutomationState, h: &FakeHost, id: &str) -> String {
    task(st, h, id)["status"].as_str().unwrap_or("missing").to_string()
}

fn order(st: &AutomationState, h: &FakeHost) -> Vec<String> {
    view(st, h).tasks.iter().map(|t| t.task.id.clone()).collect()
}

fn act(st: &AutomationState, h: &FakeHost, id: &str, action: TaskAction) -> Result<BoardView, String> {
    boards::task_action(st, h, "ws-1", id, action)
}

#[test]
fn a_task_on_standby_does_not_start_even_with_free_slots_until_released_at_the_bottom() {
    let (st, h) = serial();
    boards::board_set(&st, &h, "ws-1", None, Some(true)).unwrap();
    queue(&st, &h, vec![spec("a", &[]), spec("b", &[]), spec("c", &[])]);
    act(&st, &h, "a", TaskAction::Standby).unwrap();
    assert_eq!(status_of(&st, &h, "a"), "standby");
    boards::board_set(&st, &h, "ws-1", None, Some(false)).unwrap();
    assert_eq!((status_of(&st, &h, "a"), status_of(&st, &h, "b")), ("standby".into(), "running".into()));

    // Rilasciato, torna in coda in fondo: parte dopo `c`.
    let v = act(&st, &h, "a", TaskAction::Release).unwrap();
    assert_eq!(v.tasks.iter().find(|t| t.task.id == "a").unwrap().task.status(), TaskStatus::Queued);
    assert_eq!(order(&st, &h), ["b", "c", "a"]);
    finish(&st, &h, &session_of(&st, &h, "b"), "completed");
    assert_eq!((status_of(&st, &h, "c"), status_of(&st, &h, "a")), ("running".into(), "queued".into()));
    finish(&st, &h, &session_of(&st, &h, "c"), "completed");
    assert_eq!(status_of(&st, &h, "a"), "running");
}

#[test]
fn only_a_queued_task_goes_on_standby_and_only_a_standby_task_is_released() {
    let (st, h) = serial();
    queue(&st, &h, vec![spec("a", &[]), spec("b", &[])]);
    assert_eq!(status_of(&st, &h, "a"), "running");
    let e = act(&st, &h, "a", TaskAction::Standby).unwrap_err();
    assert!(e.contains("only queued tasks can be put on standby"), "{e}");
    let e = act(&st, &h, "b", TaskAction::Release).unwrap_err();
    assert!(e.contains("only standby tasks can be released"), "{e}");
}

#[test]
fn a_standby_task_is_edited_and_deleted_like_a_queued_one_but_not_reordered() {
    let (st, h) = serial();
    boards::board_set(&st, &h, "ws-1", None, Some(true)).unwrap();
    queue(&st, &h, vec![spec("a", &[]), spec("b", &[])]);
    act(&st, &h, "a", TaskAction::Standby).unwrap();
    boards::task_update(&st, &h, "ws-1", "a", &json!({"title": "Renamed"})).unwrap();
    assert_eq!((task(&st, &h, "a")["title"].as_str(), status_of(&st, &h, "a")), (Some("Renamed"), "standby".into()));
    let e = boards::task_move(&st, &h, "ws-1", "a", None).unwrap_err();
    assert!(e.contains("only queued tasks can be reordered"), "{e}");
    assert!(boards::task_move(&st, &h, "ws-1", "b", Some("a")).is_err());
    act(&st, &h, "a", TaskAction::Delete).unwrap();
    assert_eq!(order(&st, &h), ["b"]);
}

#[test]
fn retry_on_standby_holds_the_failed_task_at_the_bottom() {
    let (st, h) = serial();
    queue(&st, &h, vec![spec("a", &[]), spec("b", &[])]);
    act(&st, &h, "a", TaskAction::Stop).unwrap();
    assert_eq!(status_of(&st, &h, "b"), "running");
    act(&st, &h, "a", TaskAction::RetryStandby).unwrap();
    assert_eq!(order(&st, &h), ["b", "a"]);
    let a = task(&st, &h, "a");
    assert_eq!(
        (a["status"].as_str(), a["previous_attempt"]["note"].as_str()),
        (Some("standby"), Some("stopped by the user"))
    );
    finish(&st, &h, &session_of(&st, &h, "b"), "completed");
    assert_eq!(status_of(&st, &h, "a"), "standby", "il posto e' libero ma il task e' trattenuto");
    act(&st, &h, "a", TaskAction::Release).unwrap();
    assert_eq!(status_of(&st, &h, "a"), "running");
}

#[test]
fn the_dependents_of_a_standby_task_wait_for_it() {
    let (st, h) = serial();
    boards::board_set(&st, &h, "ws-1", None, Some(true)).unwrap();
    queue(&st, &h, vec![spec("a", &[]), spec("b", &["a"])]);
    act(&st, &h, "a", TaskAction::Standby).unwrap();
    boards::board_set(&st, &h, "ws-1", None, Some(false)).unwrap();
    assert_eq!(status_of(&st, &h, "b"), "queued");
    assert_eq!(task(&st, &h, "b")["waiting_on"], json!(["a"]));
    assert!(h.spawns().is_empty());
    act(&st, &h, "a", TaskAction::Release).unwrap();
    finish(&st, &h, &session_of(&st, &h, "a"), "completed");
    assert_eq!(status_of(&st, &h, "b"), "running");
}
