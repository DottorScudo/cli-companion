//! Accettazione parziale di una proposta (entrano in coda solo i task scelti)
//! e accettazione in stand-by.

use super::*;
use crate::board::Acceptance;

fn ids_of(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

/// Propone `tasks` e ritorna l'id della proposta.
fn propose(st: &AutomationState, h: &FakeHost, tasks: Vec<Value>) -> String {
    let r = call(st, h, INTAKE, "propose_tasks", json!({ "tasks": tasks })).unwrap();
    r["proposal"].as_str().unwrap().to_string()
}

fn decide(st: &AutomationState, h: &FakeHost, proposal: &str, ids: &[&str]) -> Result<BoardView, String> {
    let ids = ids_of(ids);
    boards::proposal_decide_selected(st, h, "ws-1", proposal, true, Acceptance { task_ids: Some(&ids), standby: false })
}

fn queued_ids(st: &AutomationState, h: &FakeHost) -> Vec<String> {
    view(st, h).tasks.iter().map(|t| t.task.id.clone()).collect()
}

fn fixture() -> (AutomationState, FakeHost, String) {
    let (st, h) = (AutomationState::default(), FakeHost::with_delivery(DeliveryMode::Commit, false));
    let pid = propose(&st, &h, vec![spec("a", &[]), spec("b", &["a"]), spec("c", &[])]);
    (st, h, pid)
}

#[test]
fn only_the_chosen_tasks_are_queued_in_proposal_order_and_the_proposal_is_consumed() {
    let (st, h, pid) = fixture();
    let v = decide(&st, &h, &pid, &["c", "a"]).unwrap();
    assert!(v.proposals.is_empty(), "the rest of the proposal is discarded");
    assert_eq!(queued_ids(&st, &h), ["a", "c"]);
    assert_eq!(task(&st, &h, "b"), Value::Null);
}

#[test]
fn a_dependency_left_out_of_the_selection_is_refused_and_the_proposal_stays() {
    let (st, h, pid) = fixture();
    let e = decide(&st, &h, &pid, &["b"]).unwrap_err();
    assert!(e.contains("b -> a"), "{e}");
    assert!(e.contains("dipendenza"), "message for the interface: {e}");
    assert_eq!(view(&st, &h).proposals.len(), 1);
    assert!(queued_ids(&st, &h).is_empty());
}

#[test]
fn a_dependency_on_a_task_already_queued_stays_valid() {
    let (st, h, first) = fixture();
    decide(&st, &h, &first, &["a"]).unwrap();
    let second = propose(&st, &h, vec![spec("n", &["a"])]);
    decide(&st, &h, &second, &["n"]).unwrap();
    assert_eq!(task(&st, &h, "n")["waiting_on"], json!(["a"]));
}

#[test]
fn an_id_outside_the_proposal_is_refused() {
    let (st, h, pid) = fixture();
    let e = decide(&st, &h, &pid, &["a", "zzz"]).unwrap_err();
    assert!(e.contains("zzz"), "{e}");
    assert_eq!(view(&st, &h).proposals.len(), 1);
}

#[test]
fn an_empty_selection_is_refused() {
    let (st, h, pid) = fixture();
    assert!(decide(&st, &h, &pid, &[]).is_err());
    assert_eq!(view(&st, &h).proposals.len(), 1);
}

#[test]
fn without_task_ids_the_whole_proposal_is_accepted() {
    let (st, h, pid) = fixture();
    boards::proposal_decide_selected(&st, &h, "ws-1", &pid, true, Acceptance::default()).unwrap();
    assert_eq!(queued_ids(&st, &h), ["a", "b", "c"]);
}

fn statuses(st: &AutomationState, h: &FakeHost) -> Vec<(String, TaskStatus)> {
    view(st, h).tasks.iter().map(|t| (t.task.id.clone(), t.task.status())).collect()
}

#[test]
fn accepting_on_standby_holds_the_whole_proposal_and_nothing_starts() {
    let (st, h, pid) = fixture();
    let how = Acceptance { task_ids: None, standby: true };
    let v = boards::proposal_decide_selected(&st, &h, "ws-1", &pid, true, how).unwrap();
    assert!(v.proposals.is_empty());
    let all_standby = ["a", "b", "c"].map(|id| (id.to_string(), TaskStatus::Standby));
    // Lo scheduler ha girato con l'accettazione e i posti liberi: non ne avvia nessuno.
    assert_eq!(statuses(&st, &h), all_standby);
    assert!(h.spawns().is_empty());
}

#[test]
fn accepting_a_selection_on_standby_holds_only_the_chosen_tasks() {
    let (st, h, pid) = fixture();
    let ids = ids_of(&["a", "c"]);
    let how = Acceptance { task_ids: Some(&ids), standby: true };
    boards::proposal_decide_selected(&st, &h, "ws-1", &pid, true, how).unwrap();
    assert_eq!(statuses(&st, &h), [("a".to_string(), TaskStatus::Standby), ("c".to_string(), TaskStatus::Standby)]);
    assert_eq!(task(&st, &h, "b"), Value::Null);
}

#[test]
fn repository_checks_only_cover_the_accepted_tasks() {
    let (st, h) = (AutomationState::default(), FakeHost::with_delivery(DeliveryMode::Commit, false));
    let rooted = json!({"id": "r", "title": "R", "task": "x", "model": "sonnet", "bot": "general", "repo": "manca"});
    h.dirs.lock().unwrap().push("C:\\p\\manca".to_string());
    let pid = propose(&st, &h, vec![spec("a", &[]), rooted]);
    h.dirs.lock().unwrap().clear();
    assert!(decide(&st, &h, &pid, &["r"]).unwrap_err().contains("does not exist"));
    decide(&st, &h, &pid, &["a"]).unwrap();
    assert_eq!(queued_ids(&st, &h), ["a"]);
}
