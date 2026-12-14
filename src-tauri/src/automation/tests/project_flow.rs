//! Il flusso dei task aggiorna il Progetto da solo: un task `done` con un
//! obiettivo lo fa avanzare (anche dopo essere uscito dalla board), i
//! `follow_ups` finiscono nell'inbox, fallimenti e revisioni con `issues`
//! lasciano un evento, un task fallito e poi segnato come fatto completa il suo
//! obiettivo, `get_task` porta il contesto dell'obiettivo. Con il Progetto
//! spento nulla cambia e un errore del Progetto non ferma il task.

use super::project::{approve, get_project, goal_spec, propose, with_goals};
use super::*;
use crate::board::{Finished, TaskAction, TaskSpec, TaskState, MAX_FINISHED_KEPT};
use crate::project::{Project, ProjectAuthor};

/// Il worker del task `id` legge il task e lo conclude con `report`.
fn complete(st: &AutomationState, h: &FakeHost, id: &str, report: Value) {
    let session = session_of(st, h, id);
    call(st, h, &session, "get_task", json!({})).unwrap();
    call(st, h, &session, "complete_task", report).unwrap();
}

/// L'utente segna come fatto dalla board il task `id`, fallito.
fn mark_done(st: &AutomationState, h: &FakeHost, id: &str) {
    boards::task_action(st, h, "ws-1", id, TaskAction::MarkDone).unwrap();
    assert_eq!(task(st, h, id)["status"], "done");
}

fn done(summary: &str) -> Value {
    json!({"status": "completed", "summary": summary})
}

fn with_follow_ups(follow_ups: &[&str]) -> Value {
    json!({"status": "completed", "summary": "fatto", "follow_ups": follow_ups})
}

/// I completamenti registrati dell'obiettivo `goal`: (task, titolo, riepilogo).
fn completions(h: &FakeHost, goal: &str) -> Vec<(String, String, String)> {
    let project = h.project_now();
    let goal = project.goals.iter().find(|g| g.id == goal).unwrap();
    goal.completions.iter().map(|c| (c.task_id.clone(), c.title.clone(), c.summary.clone())).collect()
}

/// Gli eventi della storia con i task: (tipo, autore, riferimenti).
fn task_events(project: &Project) -> Vec<(String, String, Vec<String>)> {
    project
        .history
        .iter()
        .filter_map(|e| {
            let ProjectAuthor::Task { id } = &e.author else { return None };
            let kind = serde_json::to_value(e.kind).unwrap().as_str().unwrap().to_string();
            let refs = e.refs.iter().map(|r| format!("{}:{}", r.entity.as_str(), r.id)).collect();
            Some((kind, id.clone(), refs))
        })
        .collect()
}

fn event(kind: &str, task: &str, refs: &[&str]) -> (String, String, Vec<String>) {
    (kind.to_string(), task.to_string(), refs.iter().map(|r| r.to_string()).collect())
}

/// Il progresso dell'obiettivo `login` (in `beta`) visto da `get_project`.
fn login_progress(st: &AutomationState, h: &FakeHost) -> Value {
    get_project(st, h, json!({})).unwrap()["roadmap"][0]["goals"][0]["tasks"].clone()
}

/// Aggiunge alla board task conclusi piu' recenti di tutti, quanti bastano
/// perche' i task conclusi finora escano nell'archivio.
fn push_out_finished_tasks(st: &AutomationState, h: &FakeHost) {
    let later = now_millis() + 1_000_000;
    st.run(h, |r| {
        let board = r.boards.get_mut("ws-1").unwrap();
        for i in 0..MAX_FINISHED_KEPT {
            let spec =
                TaskSpec { id: format!("f{i}"), title: format!("F{i}"), task: "f".into(), ..TaskSpec::default() };
            let mut t = Task::from_spec(spec, 1);
            let finished_at = later + i as i64;
            t.set_state(TaskState::Done(Finished { started_at: None, finished_at, report: None }));
            board.tasks.push(t);
        }
        r.mark_dirty("ws-1");
    });
}

#[test]
fn a_done_task_moves_its_goal_forward_even_after_leaving_the_board() {
    let (st, h) = with_goals();
    queue(&st, &h, vec![goal_spec("a", &[], "login"), goal_spec("b", &[], "login")]);
    assert_eq!(login_progress(&st, &h), json!({"done": 0, "total": 2}));
    let worker = session_of(&st, &h, "a");
    complete(&st, &h, "a", done("Login con OAuth"));
    // Chiuso il tab, la pulizia del worktree libera il task per l'archivio.
    tab_closed(&st, &h, &worker);
    assert_eq!(completions(&h, "login"), [("a".into(), "Task a".into(), "Login con OAuth".into())]);
    assert_eq!(task_events(&h.project_now()), [event("task_completed", "a", &["goal:login"])]);
    assert_eq!(login_progress(&st, &h), json!({"done": 1, "total": 2}));

    push_out_finished_tasks(&st, &h);
    assert!(task(&st, &h, "a").is_null(), "the task left the board for the archive");
    assert_eq!(login_progress(&st, &h), json!({"done": 1, "total": 2}));
    let detail = get_project(&st, &h, json!({"id": "login"})).unwrap();
    assert_eq!(detail["goal"]["completions"][0]["task_id"], "a");
}

#[test]
fn follow_ups_land_in_the_inbox_once_also_without_a_goal() {
    let (st, h) = with_goals();
    queue(&st, &h, vec![spec("a", &[]), goal_spec("b", &[], "login")]);
    complete(&st, &h, "a", with_follow_ups(&["Aggiungere i test E2E", "Rivedere i log"]));
    complete(&st, &h, "b", with_follow_ups(&["aggiungere  i TEST e2e", "Documentare l'API"]));
    let project = h.project_now();
    let items: Vec<(&str, &str, &ProjectAuthor)> =
        project.backlog.iter().map(|b| (b.title.as_str(), b.id.as_str(), &b.source)).collect();
    let (a, b) = (ProjectAuthor::Task { id: "a".into() }, ProjectAuthor::Task { id: "b".into() });
    assert_eq!(
        items,
        [
            ("Aggiungere i test E2E", "aggiungere-i-test-e2e", &a),
            ("Rivedere i log", "rivedere-i-log", &a),
            ("Documentare l'API", "documentare-l-api", &b)
        ]
    );
    for item in &project.backlog {
        let (kind, state) = (serde_json::to_value(item.kind).unwrap(), serde_json::to_value(item.state).unwrap());
        assert_eq!((kind.as_str(), state.as_str(), item.goal.as_deref()), (Some("idea"), Some("inbox"), None));
    }
    let snapshot = get_project(&st, &h, json!({})).unwrap();
    assert_eq!(snapshot["backlog"].as_array().unwrap().len(), 3);
}

#[test]
fn failures_and_reviews_with_issues_leave_only_a_history_event() {
    let (st, h) = with_goals();
    let mut review = goal_spec("rev", &["w"], "login");
    review["kind"] = json!("review");
    queue(&st, &h, vec![goal_spec("a", &[], "login"), goal_spec("s", &[], "login"), goal_spec("w", &[], "login")]);
    queue(&st, &h, vec![review]);
    complete(&st, &h, "a", json!({"status": "failed", "summary": "build rotta"}));
    st.run(&h, |r| r.stop_task("ws-1", "s", 1)).unwrap();
    complete(&st, &h, "w", done("Fatto"));
    let issues =
        json!({"status": "completed", "summary": "Controllato", "verdict": "issues", "findings": ["Manca un test"]});
    complete(&st, &h, "rev", issues);
    assert_eq!(task(&st, &h, "rev")["status"], "done");
    assert_eq!(
        task_events(&h.project_now()),
        [
            event("task_failed", "a", &["goal:login"]),
            event("task_failed", "s", &["goal:login"]),
            event("task_completed", "w", &["goal:login"]),
            event("review_issues", "rev", &["goal:login"])
        ]
    );
    let recorded: Vec<String> = completions(&h, "login").into_iter().map(|(id, ..)| id).collect();
    assert_eq!(recorded, ["w"], "neither failures nor a review with issues complete the goal");
    assert_eq!(login_progress(&st, &h), json!({"done": 1, "total": 1}));
}

#[test]
fn a_failed_task_marked_done_completes_its_goal_without_resending_its_follow_ups() {
    let (st, h) = with_goals();
    queue(&st, &h, vec![goal_spec("a", &[], "login"), goal_spec("b", &[], "login")]);
    let worker = session_of(&st, &h, "a");
    let failed = json!({"status": "failed", "summary": "Login fatto, E2E instabili", "follow_ups": ["Rivedere i log"]});
    complete(&st, &h, "a", failed);
    tab_closed(&st, &h, &worker);
    assert_eq!(login_progress(&st, &h), json!({"done": 0, "total": 1}), "a failed task does not count");
    // L'utente ha gia' smistato e chiuso il follow-up portato dal fallimento.
    let close = json!([{"op": "update_backlog_item", "id": "rivedere-i-log", "set": {"state": "closed"}}]);
    approve(&st, &h, &propose(&st, &h, close).unwrap()).unwrap();

    mark_done(&st, &h, "a");
    assert_eq!(completions(&h, "login"), [("a".into(), "Task a".into(), "Login fatto, E2E instabili".into())]);
    let project = h.project_now();
    assert_eq!(
        task_events(&project),
        [
            event("task_failed", "a", &["goal:login"]),
            event("backlog_created", "a", &["backlog:rivedere-i-log"]),
            event("task_completed", "a", &["goal:login"])
        ]
    );
    let backlog: Vec<(&str, Value)> =
        project.backlog.iter().map(|b| (b.id.as_str(), serde_json::to_value(b.state).unwrap())).collect();
    assert_eq!(backlog, [("rivedere-i-log", json!("closed"))], "the follow-up already arrived with the failure");
    assert_eq!(login_progress(&st, &h), json!({"done": 1, "total": 2}));

    // "Segna come fatto" tiene il worktree: finche' c'e' il task non si archivia.
    st.run(&h, |r| r.boards.get_mut("ws-1").unwrap().tasks.iter_mut().find(|t| t.id == "a").unwrap().worktree = None);
    push_out_finished_tasks(&st, &h);
    assert!(task(&st, &h, "a").is_null(), "the task left the board for the archive");
    assert_eq!(login_progress(&st, &h), json!({"done": 1, "total": 2}));
}

#[test]
fn a_failed_task_marked_done_with_the_project_off_changes_nothing() {
    let (st, h) = with_goals();
    queue(&st, &h, vec![goal_spec("a", &[], "login")]);
    h.set_project_enabled(false);
    complete(&st, &h, "a", json!({"status": "failed", "summary": "build rotta", "follow_ups": ["Idea spenta"]}));
    let before = h.project_now();
    mark_done(&st, &h, "a");
    assert_eq!(h.project_now(), before);
    assert!(h.project_outcomes().is_empty(), "the Project is not even asked");
}

#[test]
fn get_task_carries_the_goal_with_its_milestone_and_decisions_in_force() {
    let (st, h) = with_goals();
    let decisions = json!([
        {"op": "update_milestone", "id": "beta", "set": {"target_date": "2027-03-31"}},
        {"op": "update_goal", "id": "login", "set": {"description": "Accesso con OAuth"}},
        {"op": "add_decision", "id": "d1", "title": "Token", "decision": "JWT", "goals": ["login"]},
        {"op": "add_decision", "id": "d2", "title": "Sessioni", "decision": "Sessioni opache", "goals": ["login"]},
        {"op": "supersede_decision", "id": "d1", "by": "d2"}
    ]);
    let id = propose(&st, &h, decisions).unwrap();
    approve(&st, &h, &id).unwrap();
    queue(&st, &h, vec![goal_spec("a", &[], "login"), spec("b", &[])]);
    let get_task = |id: &str| call(&st, &h, &session_of(&st, &h, id), "get_task", json!({})).unwrap();
    assert_eq!(
        get_task("a")["goal"],
        json!({
            "id": "login", "title": "Login", "description": "Accesso con OAuth",
            "milestone": {"title": "Beta", "target_date": "2027-03-31"},
            "decisions": [{"title": "Sessioni", "decision": "Sessioni opache"}]
        })
    );
    assert!(get_task("b").get("goal").is_none(), "no goal, no block");
    h.set_project_enabled(false);
    assert!(get_task("a").get("goal").is_none(), "the Project is off");
}

#[test]
fn with_the_project_off_nothing_changes_and_a_write_error_never_blocks_the_task() {
    let (st, h) = with_goals();
    queue(&st, &h, vec![goal_spec("a", &[], "login"), spec("b", &[]), goal_spec("c", &[], "login"), spec("d", &[])]);
    let before = h.project_now();
    h.set_project_enabled(false);
    complete(&st, &h, "a", with_follow_ups(&["Idea spenta"]));
    assert_eq!(task(&st, &h, "a")["status"], "done");
    assert_eq!(h.project_now(), before);
    assert!(h.project_outcomes().is_empty(), "the Project is not even asked");

    h.set_project_enabled(true);
    complete(&st, &h, "b", done("niente da registrare"));
    assert!(h.project_outcomes().is_empty(), "no goal and no follow-ups: nothing to send");

    h.fail_project_writes();
    complete(&st, &h, "c", with_follow_ups(&["Idea persa"]));
    assert_eq!(h.project_outcomes(), ["c"]);
    assert_eq!(task(&st, &h, "c")["status"], "done");
    assert_eq!(h.project_now(), before);
    // Il worker successivo parte e consegna come sempre.
    complete(&st, &h, "d", done("ok"));
    assert_eq!(task(&st, &h, "d")["status"], "done");
}
