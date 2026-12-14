//! I tool del Progetto (`get_project`, `propose_project_changes`) e il campo
//! `goal` dei task: esistono solo per una sessione normale con il Progetto
//! acceso; l'obiettivo di un task deve esistere ed essere aperto, anche
//! all'accettazione della proposta.

use super::*;
use crate::automation::project::{project_off, task_links};

const OFF: &str = "the Project is disabled for this workspace: the user can enable it in the workspace settings";

/// Board e Progetto acceso con la milestone `beta`, l'obiettivo aperto `login`
/// (in `beta`) e l'obiettivo chiuso `old`, gia' approvati.
pub(super) fn with_goals() -> (AutomationState, FakeHost) {
    let (st, h) = (AutomationState::default(), FakeHost::with_delivery(DeliveryMode::Pr, true));
    h.set_project_enabled(true);
    let ops = json!([
        {"op": "create_milestone", "id": "beta", "title": "Beta"},
        {"op": "create_goal", "id": "login", "title": "Login", "milestone": "beta"},
        {"op": "create_goal", "id": "old", "title": "Vecchio"},
        {"op": "update_goal", "id": "old", "set": {"state": "done"}}
    ]);
    let id = propose(&st, &h, ops).unwrap();
    approve(&st, &h, &id).unwrap();
    (st, h)
}

pub(super) fn propose(st: &AutomationState, h: &FakeHost, ops: Value) -> Result<String, String> {
    let r = call(st, h, INTAKE, "propose_project_changes", json!({"reason": "Piano", "ops": ops}))?;
    Ok(r["proposal"].as_str().unwrap().to_string())
}

/// L'utente approva nell'app: come `project_proposal_decide`, con i task collegati della board.
pub(super) fn approve(st: &AutomationState, h: &FakeHost, id: &str) -> Result<(), String> {
    let links = st.with_board_tasks("ws-1", task_links);
    let mut project = h.project_now();
    project.approve_proposal(id, &links, now_millis()).map_err(|e| e.message_en())?;
    h.set_project(project);
    Ok(())
}

/// Un task proposto con l'obiettivo `goal`.
pub(super) fn goal_spec(id: &str, deps: &[&str], goal: &str) -> Value {
    let mut s = spec(id, deps);
    s["goal"] = json!(goal);
    s
}

pub(super) fn get_project(st: &AutomationState, h: &FakeHost, params: Value) -> Result<Value, String> {
    call(st, h, INTAKE, "get_project", params)
}

#[test]
fn the_project_tools_answer_only_a_session_whose_project_is_on() {
    let (st, h, worker) = running(DeliveryMode::Pr, true);
    assert!(call(&st, &h, INTAKE, "whoami", json!({})).unwrap().get("project").is_none());
    for method in ["get_project", "propose_project_changes"] {
        assert_eq!(call(&st, &h, INTAKE, method, json!({})).unwrap_err(), OFF, "{method}");
    }
    assert_eq!(project_off(), OFF);
    h.set_project_enabled(true);
    assert_eq!(call(&st, &h, INTAKE, "whoami", json!({})).unwrap()["project"], true);
    assert!(get_project(&st, &h, json!({})).is_ok());
    for method in ["get_project", "propose_project_changes"] {
        let e = call(&st, &h, &worker, method, json!({})).unwrap_err();
        assert_eq!(e, format!("{method} is not available to automated sessions"));
    }
}

#[test]
fn get_project_returns_the_snapshot_with_the_progress_of_the_linked_tasks() {
    let (st, h) = with_goals();
    queue(&st, &h, vec![goal_spec("a", &[], "login"), goal_spec("b", &["a"], "login"), spec("c", &[])]);
    let v = get_project(&st, &h, json!({})).unwrap();
    assert_eq!(v["enabled"], true);
    let beta = &v["roadmap"][0];
    assert_eq!((beta["id"].as_str(), beta["tasks"]["total"].as_u64()), (Some("beta"), Some(2)));
    assert_eq!(beta["goals"][0]["tasks"], json!({"done": 0, "total": 2}));
    assert_eq!(v["goals_without_milestone"], json!([]), "a closed goal is left out");
    assert_eq!(v["history"].as_array().unwrap().len(), 5);
    let detail = get_project(&st, &h, json!({"id": "login"})).unwrap();
    let tasks: Vec<&str> =
        detail["goal"]["linked_tasks"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap()).collect();
    assert_eq!(tasks, ["a", "b"]);
    assert_eq!(detail["goal"]["linked_tasks"][1]["status"], "queued");
    let e = get_project(&st, &h, json!({"id": "nope"})).unwrap_err();
    assert_eq!(e, "no milestone, goal, backlog item or decision with id nope");
    let e = get_project(&st, &h, json!({"goal": "login"})).unwrap_err();
    assert_eq!(e, "unknown field 'goal' (allowed: id)");
}

#[test]
fn a_proposal_is_pending_until_the_user_decides_and_can_be_replaced() {
    let (st, h) = with_goals();
    let r = call(
        &st,
        &h,
        INTAKE,
        "propose_project_changes",
        json!({"reason": "Esportazione", "ops": [{"op": "create_goal", "id": "export", "title": "Export"}]}),
    )
    .unwrap();
    assert_eq!(
        (r["status"].as_str(), r["message"].as_str().map(|m| m.contains("Do not wait"))),
        (Some("pending"), Some(true))
    );
    let first = r["proposal"].as_str().unwrap().to_string();
    let project = h.project_now();
    assert_eq!(project.proposals.len(), 1);
    assert_eq!(project.proposals[0].author, crate::project::ProjectAuthor::Pm);
    assert!(project.goals.iter().all(|g| g.id != "export"), "nothing changes before the decision");
    let pending = &get_project(&st, &h, json!({})).unwrap()["pending_proposals"];
    assert_eq!(pending, &json!([{"id": first, "by": "pm", "reason": "Esportazione", "operations": 1}]));
    let replace = json!({
        "reason": "Meglio due", "replaces": first,
        "ops": [{"op": "create_goal", "id": "export", "title": "Export"}, {"op": "create_goal", "id": "csv", "title": "Csv"}]
    });
    let second = call(&st, &h, INTAKE, "propose_project_changes", replace).unwrap()["proposal"].clone();
    let project = h.project_now();
    let ids: Vec<&str> = project.proposals.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, [second.as_str().unwrap()]);
    assert_eq!(project.proposals[0].operations.len(), 2);
}

#[test]
fn an_invalid_proposal_is_rejected_whole_with_the_failing_operation() {
    let (st, h) = with_goals();
    let before = h.project_now();
    let e = propose(
        &st,
        &h,
        json!([{"op": "create_goal", "id": "g2", "title": "Ok"}, {"op": "create_goal", "id": "g3", "title": "No", "milestone": "nope"}]),
    )
    .unwrap_err();
    assert_eq!(e, "operations[1]: milestone not found: nope");
    let e = propose(&st, &h, json!([{"op": "rename_goal", "id": "login"}])).unwrap_err();
    assert!(e.starts_with("operations[0]: unknown variant `rename_goal`"), "{e}");
    let e = propose(&st, &h, json!([{"op": "create_goal", "id": "g4", "title": "T", "colour": "red"}])).unwrap_err();
    assert!(e.starts_with("operations[0]: unknown field `colour`"), "{e}");
    let too_many: Vec<Value> =
        (0..=crate::project::OPS_MAX).map(|i| json!({"op": "remove_goal", "id": format!("g{i}")})).collect();
    assert_eq!(propose(&st, &h, Value::Array(too_many)).unwrap_err(), "too many operations in one proposal (max 100)");
    assert_eq!(propose(&st, &h, json!([])).unwrap_err(), "operations is empty");
    let bad = |params: Value| call(&st, &h, INTAKE, "propose_project_changes", params).unwrap_err();
    assert_eq!(bad(json!({"reason": "R"})), "ops is missing (an array of operations)");
    assert_eq!(bad(json!({"reason": "R", "ops": {}})), "ops must be an array of operations");
    assert_eq!(bad(json!({"ops": []})), "reason is missing");
    assert_eq!(bad(json!({"reason": " ", "ops": [{"op": "remove_goal", "id": "old"}]})), "reason is missing");
    assert_eq!(
        bad(json!({"reason": "R", "ops": [], "operations": []})),
        "unknown field 'operations' (allowed: reason, ops, replaces)"
    );
    let replace = json!({"reason": "R", "replaces": "pp-9", "ops": [{"op": "remove_goal", "id": "old"}]});
    assert_eq!(bad(replace), "project proposal not found: pp-9");
    assert_eq!(h.project_now(), before);
}

#[test]
fn a_goal_with_linked_tasks_is_dropped_not_removed() {
    let (st, h) = with_goals();
    queue(&st, &h, vec![goal_spec("a", &[], "login")]);
    let e = propose(&st, &h, json!([{"op": "remove_goal", "id": "login"}])).unwrap_err();
    assert_eq!(
        e,
        "operations[0]: goal login is still referenced by tasks, backlog items or decisions: set its state to dropped instead"
    );
    let id = propose(&st, &h, json!([{"op": "update_goal", "id": "login", "set": {"state": "dropped"}}])).unwrap();
    approve(&st, &h, &id).unwrap();
    // Un obiettivo senza task si rimuove; uno che li riceve dopo la proposta no, all'approvazione.
    let id = propose(&st, &h, json!([{"op": "create_goal", "id": "api", "title": "Api"}])).unwrap();
    approve(&st, &h, &id).unwrap();
    let remove = propose(&st, &h, json!([{"op": "remove_goal", "id": "api"}])).unwrap();
    queue(&st, &h, vec![goal_spec("b", &[], "api")]);
    assert!(approve(&st, &h, &remove).unwrap_err().contains("goal api is still referenced by tasks"));
}

#[test]
fn a_task_goal_must_be_an_open_goal_of_a_project_that_is_on() {
    let (st, h) = with_goals();
    let propose_task = |task: Value| call(&st, &h, INTAKE, "propose_tasks", json!({"tasks": [task]}));
    assert_eq!(propose_task(goal_spec("a", &[], "nope")).unwrap_err(), "task 'a': goal not found: nope");
    assert_eq!(
        propose_task(goal_spec("a", &[], "old")).unwrap_err(),
        "task 'a': goal old is not open: link tasks only to open goals"
    );
    assert_eq!(propose_task(goal_spec("a", &[], "Bad!")).unwrap_err(), "tasks[0]: invalid goal id: Bad!");
    h.set_project_enabled(false);
    assert_eq!(
        propose_task(goal_spec("a", &[], "login")).unwrap_err(),
        format!("task 'a': cannot link goal login: {OFF}")
    );
    assert!(propose_task(spec("a", &[])).is_ok(), "without a goal nothing changes");
    h.set_project_enabled(true);
    queue(&st, &h, vec![goal_spec("b", &[], "login")]);
    assert_eq!(task(&st, &h, "b")["goal"], "login");
    assert_eq!(h.saved.lock().unwrap()["ws-1"].task("b").unwrap().goal.as_deref(), Some("login"));
    assert!(task(&st, &h, "a").is_null(), "still a pending proposal");
}

#[test]
fn the_goal_is_checked_again_when_the_proposal_is_accepted() {
    let (st, h) = with_goals();
    let r = call(&st, &h, INTAKE, "propose_tasks", json!({"tasks": [goal_spec("a", &[], "login")]})).unwrap();
    let pid = r["proposal"].as_str().unwrap().to_string();
    let id = propose(&st, &h, json!([{"op": "update_goal", "id": "login", "set": {"state": "dropped"}}])).unwrap();
    approve(&st, &h, &id).unwrap();
    let e = boards::proposal_decide(&st, &h, "ws-1", &pid, true).unwrap_err();
    assert_eq!(e, "task 'a': goal login is not open: link tasks only to open goals");
    assert_eq!(view(&st, &h).proposals.len(), 1, "the proposal stays: the user can discard it");
    assert!(task(&st, &h, "a").is_null());
}

#[test]
fn update_proposal_and_update_task_check_a_new_goal_only() {
    let (st, h) = with_goals();
    let r = call(&st, &h, INTAKE, "propose_tasks", json!({"tasks": [spec("p", &[])]})).unwrap();
    let pid = r["proposal"].as_str().unwrap().to_string();
    let update = |tasks: Value| call(&st, &h, INTAKE, "update_proposal", json!({"id": pid, "tasks": tasks}));
    assert_eq!(
        update(json!([goal_spec("p", &[], "old")])).unwrap_err(),
        "task 'p': goal old is not open: link tasks only to open goals"
    );
    update(json!([goal_spec("p", &[], "login")])).unwrap();
    let p = call(&st, &h, INTAKE, "get_proposal", json!({"id": pid})).unwrap();
    assert_eq!(p["proposal"]["tasks"][0]["goal"], "login");

    // `b` aspetta `a`: resta in coda e si puo' modificare.
    queue(&st, &h, vec![spec("a", &[]), spec("b", &["a"])]);
    let edit = |patch: Value| {
        let mut patch = patch;
        patch["id"] = json!("b");
        call(&st, &h, INTAKE, "update_task", patch)
    };
    assert_eq!(edit(json!({"goal": "nope"})).unwrap_err(), "task 'b': goal not found: nope");
    assert_eq!(edit(json!({"goal": "login"})).unwrap()["task"]["goal"], "login");
    let id = propose(&st, &h, json!([{"op": "update_goal", "id": "login", "set": {"state": "done"}}])).unwrap();
    approve(&st, &h, &id).unwrap();
    // L'obiettivo ora e' chiuso ma non cambia: il task resta modificabile e collegato.
    assert_eq!(edit(json!({"title": "Nuovo titolo"})).unwrap()["task"]["goal"], "login");
    assert!(edit(json!({"goal": null})).unwrap()["task"].get("goal").is_none());
    assert_eq!(
        edit(json!({"goal": "login"})).unwrap_err(),
        "task 'b': goal login is not open: link tasks only to open goals"
    );
}
