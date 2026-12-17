use super::*;
use crate::agents::Readiness;
use crate::board::{schedule, SpecContext, TaskSpec, TaskStatus, RANK_STEP};
use crate::workspaces::{Delivery, DeliveryMode, MergeMethod};
use std::collections::HashSet;

/// Una board con i task `ids` in coda e ranghi crescenti a partire da `first` (passo `RANK_STEP`).
fn board(ws: &str, ids: &[&str], first: i64) -> Board {
    let specs: Vec<TaskSpec> = ids
        .iter()
        .map(|id| TaskSpec { id: id.to_string(), title: id.to_string(), task: "t".into(), ..TaskSpec::default() })
        .collect();
    let mut b = Board::new(ws);
    b.check_specs(&specs, &HashSet::new(), SpecContext::default()).unwrap();
    b.push_specs(specs, 1);
    for (i, t) in b.tasks.iter_mut().enumerate() {
        t.rank = Some(first + i as i64 * RANK_STEP);
    }
    b
}

/// Consegna in parallelo con i worktree: nessun repository occupato.
fn parallel() -> SchedCtx {
    SchedCtx {
        delivery: Delivery { mode: DeliveryMode::Pr, parallel: true, merge_method: MergeMethod::Squash },
        gate_open: true,
    }
}

/// Commit sul posto: un task per repository.
fn serial() -> SchedCtx {
    SchedCtx {
        delivery: Delivery { mode: DeliveryMode::Commit, parallel: false, merge_method: MergeMethod::Squash },
        gate_open: true,
    }
}

fn lanes<'a>(boards: &[(&'a Board, SchedCtx)], gate: &'a AgentGate) -> Vec<GlobalLane<'a>> {
    boards.iter().map(|(board, ctx)| GlobalLane { board, ctx: *ctx, gate }).collect()
}

fn names(chosen: &[TaskRef]) -> Vec<String> {
    chosen.iter().map(|r| format!("{}/{}", r.workspace_id, r.task_id)).collect()
}

/// Tre progetti con ranghi intrecciati: a1 < b1 < c1 < a2 < b2 < c2.
fn three() -> (Board, Board, Board) {
    (board("a", &["a1", "a2"], 0), board("b", &["b1", "b2"], 1), board("c", &["c1", "c2"], 2))
}

#[test]
fn the_global_queue_starts_tasks_in_rank_order_up_to_the_global_limit() {
    let (a, b, c) = three();
    let none = AgentGate::default();
    let all = [(&a, parallel()), (&b, parallel()), (&c, parallel())];
    assert_eq!(names(&schedule_global(&lanes(&all, &none), 1)), ["a/a1"]);
    assert_eq!(names(&schedule_global(&lanes(&all, &none), 4)), ["a/a1", "b/b1", "c/c1", "a/a2"]);
    // L'ordine delle board non conta: decide il rango.
    let reversed = [(&c, parallel()), (&b, parallel()), (&a, parallel())];
    assert_eq!(names(&schedule_global(&lanes(&reversed, &none), 2)), ["a/a1", "b/b1"]);
}

#[test]
fn running_tasks_of_every_board_count_toward_the_limit() {
    let (mut a, b, c) = three();
    a.start_task("a1", 1).unwrap();
    let none = AgentGate::default();
    let all = [(&a, parallel()), (&b, parallel()), (&c, parallel())];
    assert!(schedule_global(&lanes(&all, &none), 1).is_empty(), "il posto e' preso");
    assert_eq!(names(&schedule_global(&lanes(&all, &none), 2)), ["b/b1"]);
    // Un limite piu' basso dei task in corso non ne ferma nessuno: semplicemente non ne parte un altro.
    let mut b2 = b.clone();
    b2.start_task("b1", 1).unwrap();
    let all = [(&a, parallel()), (&b2, parallel()), (&c, parallel())];
    assert!(schedule_global(&lanes(&all, &none), 1).is_empty());
}

#[test]
fn a_blocked_project_does_not_stop_the_others() {
    let (mut a, b, c) = three();
    let none = AgentGate::default();
    // In pausa.
    a.paused = true;
    let all = [(&a, parallel()), (&b, parallel()), (&c, parallel())];
    assert_eq!(names(&schedule_global(&lanes(&all, &none), 1)), ["b/b1"]);
    a.paused = false;
    // Fuori fascia oraria (o archiviato).
    let closed = SchedCtx { gate_open: false, ..parallel() };
    let all = [(&a, closed), (&b, parallel()), (&c, parallel())];
    assert_eq!(names(&schedule_global(&lanes(&all, &none), 1)), ["b/b1"]);
    // Repository occupato: a2 aspetta a1 (commit sul posto), parte b1.
    a.start_task("a1", 1).unwrap();
    let all = [(&a, serial()), (&b, serial()), (&c, serial())];
    assert_eq!(names(&schedule_global(&lanes(&all, &none), 2)), ["b/b1"]);
    // max_parallel della board raggiunto.
    let mut full = board("a", &["a1", "a2"], 0);
    full.max_parallel = 1;
    full.start_task("a1", 1).unwrap();
    let all = [(&full, parallel()), (&b, parallel())];
    assert_eq!(names(&schedule_global(&lanes(&all, &none), 3)), ["b/b1", "b/b2"]);
}

#[test]
fn a_task_whose_agent_is_not_ready_waits_and_the_next_one_starts() {
    let (mut a, b, _) = three();
    a.task_mut("a1").unwrap().agent = "slow".into();
    let gate = AgentGate::build(["slow"], &mut |_| Some(Readiness::NotInstalled));
    let none = AgentGate::default();
    let lanes = vec![
        GlobalLane { board: &a, ctx: parallel(), gate: &gate },
        GlobalLane { board: &b, ctx: parallel(), gate: &none },
    ];
    assert_eq!(names(&schedule_global(&lanes, 1)), ["b/b1"]);
}

#[test]
fn standby_tasks_and_tasks_waiting_for_dependencies_do_not_start() {
    let (mut a, b, _) = three();
    a.task_mut("a1").unwrap().set_status(TaskStatus::Standby);
    a.task_mut("a2").unwrap().depends_on = vec!["a1".into()];
    let none = AgentGate::default();
    let all = [(&a, parallel()), (&b, parallel())];
    assert_eq!(names(&schedule_global(&lanes(&all, &none), 3)), ["b/b1", "b/b2"]);
}

#[test]
fn with_one_board_and_a_large_limit_it_matches_the_per_project_scheduler() {
    let mut a = board("a", &["a1", "a2", "a3", "a4"], 0);
    a.max_parallel = 2;
    let none = AgentGate::default();
    for ctx in [parallel(), serial()] {
        let global: Vec<String> =
            schedule_global(&lanes(&[(&a, ctx)], &none), 16).into_iter().map(|r| r.task_id).collect();
        assert_eq!(global, schedule(&a, &ctx, &none));
    }
}
