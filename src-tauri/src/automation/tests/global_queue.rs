//! La coda globale dai comandi della UI: un'unica coda per i task di tutti i
//! progetti, nell'ordine scelto dall'utente, con un limite di task in corso per
//! tutta l'app. Con la coda per progetto tutto resta come prima.

use super::*;
use crate::board::{TaskAction, TaskRef};
use crate::schedule::QueueMode;

const PROJECTS: [&str; 3] = ["ws-1", "ws-2", "ws-3"];

fn host() -> (AutomationState, FakeHost) {
    (AutomationState::default(), FakeHost::with_delivery(DeliveryMode::Commit, false))
}

fn set_queue(st: &AutomationState, h: &FakeHost, mode: QueueMode, limit: u8) {
    let s = Schedule { queue_mode: mode, global_max_parallel: limit, ..Schedule::default() };
    st.schedule_set(h, s, now_millis()).unwrap();
}

fn pause(st: &AutomationState, h: &FakeHost, ws: &str, paused: bool) {
    boards::board_set(st, h, ws, None, Some(paused)).unwrap();
}

fn add(st: &AutomationState, h: &FakeHost, ws: &str, id: &str) {
    boards::task_create(st, h, ws, &spec(id, &[])).unwrap();
}

fn task_in(st: &AutomationState, h: &FakeHost, ws: &str, id: &str) -> Value {
    st.view(h, ws).unwrap().tasks.iter().find(|t| t.task.id == id).map(|t| t.to_json(true)).unwrap_or(Value::Null)
}

fn status_in(st: &AutomationState, h: &FakeHost, ws: &str, id: &str) -> String {
    task_in(st, h, ws, id)["status"].as_str().unwrap_or("missing").to_string()
}

/// I task in corso di tutti i progetti, come `ws/id`.
fn running_all(st: &AutomationState, h: &FakeHost) -> Vec<String> {
    let mut out = Vec::new();
    for ws in PROJECTS {
        let v = st.view(h, ws).unwrap();
        out.extend(
            v.tasks.iter().filter(|t| t.task.status() == TaskStatus::Running).map(|t| format!("{ws}/{}", t.task.id)),
        );
    }
    out
}

/// La coda globale come la vede la UI: i task in attesa di tutti i progetti per rango.
fn global_order(st: &AutomationState, h: &FakeHost) -> Vec<String> {
    let mut all: Vec<(i64, String)> = Vec::new();
    for ws in PROJECTS {
        for t in st.view(h, ws).unwrap().tasks.iter().filter(|t| t.task.status().is_waiting()) {
            all.push((t.task.rank.expect("ogni task in attesa ha un rango"), format!("{ws}/{}", t.task.id)));
        }
    }
    all.sort();
    all.into_iter().map(|(_, n)| n).collect()
}

fn finish_in(st: &AutomationState, h: &FakeHost, ws: &str, id: &str) {
    let session = task_in(st, h, ws, id)["session"].as_str().expect("task con worker").to_string();
    finish(st, h, &session, "completed");
}

/// Coda globale con `limit`, tre progetti in pausa con a1, a2 (ws-1), b1 (ws-2), c1 (ws-3).
fn paused_three(limit: u8) -> (AutomationState, FakeHost) {
    let (st, h) = host();
    set_queue(&st, &h, QueueMode::Global, limit);
    for ws in PROJECTS {
        pause(&st, &h, ws, true);
    }
    add(&st, &h, "ws-1", "a1");
    add(&st, &h, "ws-1", "a2");
    add(&st, &h, "ws-2", "b1");
    add(&st, &h, "ws-3", "c1");
    (st, h)
}

#[test]
fn per_project_queues_still_run_each_project_on_its_own() {
    let (st, h) = host();
    for ws in PROJECTS {
        add(&st, &h, ws, "t1");
        add(&st, &h, ws, "t2");
    }
    // Un task per repository in ogni progetto, insieme: il limite globale (1) non conta.
    assert_eq!(running_all(&st, &h), ["ws-1/t1", "ws-2/t1", "ws-3/t1"]);
    // L'ordine del progetto decide, non il rango.
    boards::task_action(&st, &h, "ws-1", "t2", TaskAction::ToTop).unwrap();
    finish_in(&st, &h, "ws-1", "t1");
    assert_eq!(status_in(&st, &h, "ws-1", "t2"), "running");
    assert_eq!(status_in(&st, &h, "ws-2", "t2"), "queued");
}

#[test]
fn with_limit_one_a_single_task_runs_at_a_time_in_the_global_order() {
    let (st, h) = paused_three(1);
    assert_eq!(global_order(&st, &h), ["ws-1/a1", "ws-1/a2", "ws-2/b1", "ws-3/c1"]);
    // c1 prima di a2, da un altro progetto.
    boards::queue_move(&st, &h, "ws-3", "c1", Some(&TaskRef::new("ws-1", "a2"))).unwrap();
    assert_eq!(global_order(&st, &h), ["ws-1/a1", "ws-3/c1", "ws-1/a2", "ws-2/b1"]);
    for ws in PROJECTS {
        pause(&st, &h, ws, false);
    }
    for next in ["ws-1/a1", "ws-3/c1", "ws-1/a2", "ws-2/b1"] {
        assert_eq!(running_all(&st, &h), [next]);
        let (ws, id) = next.split_once('/').unwrap();
        finish_in(&st, &h, ws, id);
    }
    assert!(running_all(&st, &h).is_empty());
}

#[test]
fn a_blocked_project_does_not_stop_the_others() {
    // In pausa: parte il primo dei progetti aperti.
    let (st, h) = paused_three(1);
    pause(&st, &h, "ws-2", false);
    pause(&st, &h, "ws-3", false);
    assert_eq!(running_all(&st, &h), ["ws-2/b1"]);

    // Fuori fascia oraria (solo ws-1 usa le fasce).
    let (st, h) = paused_three(1);
    *h.use_schedule.lock().unwrap() = true;
    *h.minute.lock().unwrap() = 12 * 60;
    let window = crate::schedule::Window { start: "20:00".into(), end: "23:00".into() };
    let s = Schedule { enabled: true, windows: vec![window], queue_mode: QueueMode::Global, ..Schedule::default() };
    st.schedule_set(&h, s, now_millis()).unwrap();
    for ws in PROJECTS {
        pause(&st, &h, ws, false);
    }
    assert_eq!(running_all(&st, &h), ["ws-2/b1"]);

    // Repository occupato: a2 aspetta a1 (commit sul posto), con due posti parte b1.
    let (st, h) = paused_three(2);
    pause(&st, &h, "ws-1", false);
    assert_eq!(running_all(&st, &h), ["ws-1/a1"]);
    for ws in ["ws-2", "ws-3"] {
        pause(&st, &h, ws, false);
    }
    assert_eq!(running_all(&st, &h), ["ws-1/a1", "ws-2/b1"]);
}

#[test]
fn a_task_whose_agent_is_not_ready_waits_and_the_others_start() {
    let (st, h) = paused_three(1);
    let agent = task_in(&st, &h, "ws-1", "a1")["agent"].as_str().unwrap().to_string();
    // Lo stesso agente per tutti: nessuno parte, ma nessuno fallisce.
    h.set_readiness(&agent, Some(Readiness::NotInstalled));
    for ws in PROJECTS {
        pause(&st, &h, ws, false);
    }
    assert!(running_all(&st, &h).is_empty());
    h.set_readiness(&agent, Some(Readiness::Ready));
    st.recheck_agents(&h);
    assert_eq!(running_all(&st, &h), ["ws-1/a1"]);
}

#[test]
fn to_top_move_retry_and_release_keep_the_global_order_coherent() {
    let (st, h) = paused_three(1);
    // In cima alla coda globale, anche davanti a un altro progetto.
    boards::task_action(&st, &h, "ws-2", "b1", TaskAction::ToTop).unwrap();
    assert_eq!(global_order(&st, &h), ["ws-2/b1", "ws-1/a1", "ws-1/a2", "ws-3/c1"]);
    // `task_move` nella board: prima di a1 anche nella coda globale; senza `before` in fondo.
    boards::task_move(&st, &h, "ws-1", "a2", Some("a1")).unwrap();
    assert_eq!(global_order(&st, &h), ["ws-2/b1", "ws-1/a2", "ws-1/a1", "ws-3/c1"]);
    boards::task_move(&st, &h, "ws-1", "a2", None).unwrap();
    assert_eq!(global_order(&st, &h), ["ws-2/b1", "ws-1/a1", "ws-3/c1", "ws-1/a2"]);
    // La board segue l'ordine globale anche dopo un riordino fra progetti.
    boards::queue_move(&st, &h, "ws-1", "a2", Some(&TaskRef::new("ws-2", "b1"))).unwrap();
    assert_eq!(global_order(&st, &h), ["ws-1/a2", "ws-2/b1", "ws-1/a1", "ws-3/c1"]);
    let ids: Vec<String> = st.view(&h, "ws-1").unwrap().tasks.iter().map(|t| t.task.id.clone()).collect();
    assert_eq!(ids, ["a2", "a1"]);
    // Stand-by e rilascio: in fondo alla coda globale.
    boards::task_action(&st, &h, "ws-1", "a2", TaskAction::Standby).unwrap();
    assert_eq!(global_order(&st, &h)[0], "ws-1/a2", "in stand-by resta al suo posto");
    boards::task_action(&st, &h, "ws-1", "a2", TaskAction::Release).unwrap();
    assert_eq!(global_order(&st, &h), ["ws-2/b1", "ws-1/a1", "ws-3/c1", "ws-1/a2"]);
    // Riprova: in fondo.
    pause(&st, &h, "ws-2", false);
    boards::task_action(&st, &h, "ws-2", "b1", TaskAction::Stop).unwrap();
    pause(&st, &h, "ws-2", true);
    boards::task_action(&st, &h, "ws-2", "b1", TaskAction::Retry).unwrap();
    assert_eq!(global_order(&st, &h), ["ws-1/a1", "ws-3/c1", "ws-1/a2", "ws-2/b1"]);
    // Errori: solo task in coda, prima di un task in coda.
    boards::task_action(&st, &h, "ws-1", "a2", TaskAction::Standby).unwrap();
    let e = boards::queue_move(&st, &h, "ws-3", "c1", Some(&TaskRef::new("ws-1", "a2"))).unwrap_err();
    assert!(e.contains("a task can only be placed before a queued task"), "{e}");
    let e = boards::queue_move(&st, &h, "ws-1", "a2", Some(&TaskRef::new("ws-3", "c1"))).unwrap_err();
    assert!(e.contains("only queued tasks can be reordered"), "{e}");
    let e = boards::queue_move(&st, &h, "ws-1", "a1", Some(&TaskRef::new("ws-9", "x"))).unwrap_err();
    assert_eq!(e, "workspace non trovato");
}

#[test]
fn the_global_order_survives_a_restart() {
    let (st, h) = paused_three(1);
    boards::queue_move(&st, &h, "ws-3", "c1", Some(&TaskRef::new("ws-1", "a1"))).unwrap();
    st.flush_pending_saves(&h);
    // Un'app nuova rilegge i file salvati.
    let (st2, h2) = host();
    for ws in PROJECTS {
        let saved = h.saved.lock().unwrap().get(ws).cloned().expect("board salvata");
        let raw = json!({"schema_version": 6, "data": saved}).to_string();
        st2.load_board(Board::from_json(&raw, now_millis()).unwrap());
    }
    st2.rank_unranked(&PROJECTS.map(String::from));
    set_queue(&st2, &h2, QueueMode::Global, 1);
    assert_eq!(global_order(&st2, &h2), ["ws-3/c1", "ws-1/a1", "ws-1/a2", "ws-2/b1"]);
    // Prima il progetto di c1: con un altro aperto per primo partirebbe il suo task.
    for ws in ["ws-3", "ws-1", "ws-2"] {
        pause(&st2, &h2, ws, false);
    }
    assert_eq!(running_all(&st2, &h2), ["ws-3/c1"]);
}

#[test]
fn boards_from_before_the_global_queue_are_ranked_in_sidebar_then_array_order() {
    let (st, h) = host();
    let board = |ws: &str, ids: &[&str]| {
        let tasks: Vec<Value> =
            ids.iter().map(|id| json!({"id": id, "title": id, "task": "t", "status": "queued"})).collect();
        let raw = json!({"schema_version": 5, "data": {"workspace_id": ws, "paused": true, "tasks": tasks}});
        Board::from_json(&raw.to_string(), now_millis()).unwrap()
    };
    // Caricate in un ordine qualsiasi (quello dei file), la sidebar decide.
    st.load_board(board("ws-3", &["c1"]));
    st.load_board(board("ws-1", &["a1", "a2"]));
    st.load_board(board("ws-2", &["b1"]));
    st.rank_unranked(&["ws-2".to_string(), "ws-1".to_string(), "ws-3".to_string()]);
    assert_eq!(global_order(&st, &h), ["ws-2/b1", "ws-1/a1", "ws-1/a2", "ws-3/c1"]);
    // Il rango non segna le board: prima del giro del timer nulla si pubblica (ne' parte).
    st.run(&h, |_| ());
    assert!(h.saved.lock().unwrap().is_empty() && h.board_events.lock().unwrap().is_empty());
    // Al primo giro le board con i ranghi nuovi si salvano.
    st.reconcile(&h);
    assert!(h.saved.lock().unwrap().get("ws-2").unwrap().tasks[0].rank.is_some());
}

#[test]
fn changing_the_mode_or_the_limit_never_stops_running_tasks() {
    let (st, h) = host();
    for ws in PROJECTS {
        add(&st, &h, ws, "t1");
        add(&st, &h, ws, "t2");
    }
    assert_eq!(running_all(&st, &h), ["ws-1/t1", "ws-2/t1", "ws-3/t1"]);
    // Globale con limite 1: i tre in corso continuano, non ne parte un altro.
    set_queue(&st, &h, QueueMode::Global, 1);
    assert_eq!(running_all(&st, &h), ["ws-1/t1", "ws-2/t1", "ws-3/t1"]);
    finish_in(&st, &h, "ws-1", "t1");
    finish_in(&st, &h, "ws-2", "t1");
    assert_eq!(running_all(&st, &h), ["ws-3/t1"]);
    // Il limite sale: la passata globale riparte subito, nell'ordine globale.
    set_queue(&st, &h, QueueMode::Global, 2);
    assert_eq!(running_all(&st, &h), ["ws-1/t2", "ws-3/t1"]);
    // Di nuovo per progetto: ogni progetto riparte da se'.
    set_queue(&st, &h, QueueMode::PerProject, 1);
    assert_eq!(running_all(&st, &h), ["ws-1/t2", "ws-2/t2", "ws-3/t1"]);
}
