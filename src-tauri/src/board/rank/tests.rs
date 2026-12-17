use super::*;
use crate::board::{SpecContext, TaskSpec, TaskStatus};
use std::collections::HashSet;

fn board(ws: &str, ids: &[&str]) -> Board {
    let specs: Vec<TaskSpec> = ids
        .iter()
        .map(|id| TaskSpec { id: id.to_string(), title: id.to_string(), task: "t".into(), ..TaskSpec::default() })
        .collect();
    let mut b = Board::new(ws);
    b.check_specs(&specs, &HashSet::new(), SpecContext::default()).unwrap();
    b.push_specs(specs, 1);
    b
}

fn with_ranks(mut b: Board, ranks: &[Option<i64>]) -> Board {
    for (t, r) in b.tasks.iter_mut().zip(ranks) {
        t.rank = *r;
    }
    b
}

fn r(ws: &str, id: &str) -> TaskRef {
    TaskRef::new(ws, id)
}

fn names(queue: &[QueueEntry]) -> Vec<String> {
    queue.iter().map(|e| format!("{}/{}", e.task.workspace_id, e.task.task_id)).collect()
}

/// Applica il piano ai ranghi della coda e la riordina: l'ordine che ne esce.
fn after(queue: &[QueueEntry], plan: &RankPlan) -> Vec<String> {
    let mut q: Vec<QueueEntry> = queue.to_vec();
    for (task, rank) in plan {
        q.iter_mut().find(|e| e.task == *task).unwrap().rank = Some(*rank);
    }
    q.sort_by_key(|e| e.rank);
    let ranks: Vec<i64> = q.iter().filter_map(|e| e.rank).collect();
    assert!(ranks.windows(2).all(|w| w[0] < w[1]), "ranghi distinti: {ranks:?}");
    names(&q)
}

#[test]
fn the_queue_orders_by_rank_then_board_then_array_and_skips_tasks_not_waiting() {
    let mut a = with_ranks(board("a", &["a1", "a2", "a3"]), &[Some(30), None, Some(10)]);
    a.task_mut("a3").unwrap().set_status(TaskStatus::Running);
    let mut b = with_ranks(board("b", &["b1", "b2"]), &[Some(20), None]);
    b.task_mut("b2").unwrap().set_status(TaskStatus::Standby);
    // a3 e' in corso: fuori dalla coda. I senza rango in fondo, nell'ordine delle board.
    assert_eq!(names(&waiting_queue([&a, &b])), ["b/b1", "a/a1", "a/a2", "b/b2"]);
    assert_eq!(names(&waiting_queue([&b, &a])), ["b/b1", "a/a1", "b/b2", "a/a2"]);
}

#[test]
fn unranked_tasks_get_ranks_after_the_last_in_board_then_array_order() {
    // Il caso della migrazione: nessun rango, board nell'ordine della sidebar.
    let a = board("a", &["a1", "a2"]);
    let b = board("b", &["b1"]);
    let plan = rank_unranked(&waiting_queue([&b, &a]));
    assert_eq!(plan, vec![(r("b", "b1"), RANK_STEP), (r("a", "a1"), 2 * RANK_STEP), (r("a", "a2"), 3 * RANK_STEP)]);
    // Deterministico: stesso ingresso, stesso piano.
    assert_eq!(rank_unranked(&waiting_queue([&b, &a])), plan);
    // Con ranghi gia' presenti i nuovi vanno dopo il piu' alto; nessuno senza rango = niente da fare.
    let a = with_ranks(board("a", &["a1", "a2"]), &[Some(5000), None]);
    assert_eq!(rank_unranked(&waiting_queue([&a])), vec![(r("a", "a2"), 5000 + RANK_STEP)]);
    let a = with_ranks(board("a", &["a1"]), &[Some(7)]);
    assert!(rank_unranked(&waiting_queue([&a])).is_empty());
}

#[test]
fn place_takes_a_value_between_the_neighbours() {
    let a = with_ranks(board("a", &["a1", "a2"]), &[Some(1024), Some(3072)]);
    let b = with_ranks(board("b", &["b1", "b2"]), &[Some(2048), Some(4096)]);
    let q = waiting_queue([&a, &b]);
    assert_eq!(names(&q), ["a/a1", "b/b1", "a/a2", "b/b2"]);

    // Prima di b1 (fra a1 e b1): un valore solo, nessuna rinumerazione.
    let plan = place(&q, &[r("b", "b2")], Some(&r("b", "b1")));
    assert_eq!(plan, vec![(r("b", "b2"), 1536)]);
    assert_eq!(after(&q, &plan), ["a/a1", "b/b2", "b/b1", "a/a2"]);
    // In cima (prima del primo) e in fondo (nessun `before`).
    let plan = place(&q, &[r("a", "a2")], Some(&r("a", "a1")));
    assert_eq!(plan, vec![(r("a", "a2"), 0)]);
    let plan = place(&q, &[r("a", "a1")], None);
    assert_eq!(plan, vec![(r("a", "a1"), 4096 + RANK_STEP)]);
    assert_eq!(after(&q, &plan), ["b/b1", "a/a2", "b/b2", "a/a1"]);
    // Piu' task insieme, nell'ordine dato, fra due vicini.
    let plan = place(&q, &[r("b", "b2"), r("a", "a2")], Some(&r("b", "b1")));
    assert_eq!(after(&q, &plan), ["a/a1", "b/b2", "a/a2", "b/b1"]);
    // Un `before` che non e' in coda vale "in fondo"; niente da spostare, nessun piano.
    assert_eq!(after(&q, &place(&q, &[r("a", "a1")], Some(&r("z", "x")))), ["b/b1", "a/a2", "b/b2", "a/a1"]);
    assert!(place(&q, &[], None).is_empty());
}

#[test]
fn place_renumbers_the_whole_queue_when_there_is_no_room() {
    let a = with_ranks(board("a", &["a1", "a2", "a3"]), &[Some(10), Some(11), Some(12)]);
    let q = waiting_queue([&a]);
    let plan = place(&q, &[r("a", "a3")], Some(&r("a", "a2")));
    assert_eq!(after(&q, &plan), ["a/a1", "a/a3", "a/a2"]);
    assert_eq!(plan, vec![(r("a", "a1"), RANK_STEP), (r("a", "a3"), 2 * RANK_STEP), (r("a", "a2"), 3 * RANK_STEP)]);
    // Un vicino senza rango: si rinumera anche lui.
    let b = with_ranks(board("b", &["b1", "b2", "b3"]), &[Some(RANK_STEP), None, Some(5 * RANK_STEP)]);
    let q = waiting_queue([&b]);
    assert_eq!(names(&q), ["b/b1", "b/b3", "b/b2"]);
    let plan = place(&q, &[r("b", "b1")], None);
    assert_eq!(after(&q, &plan), ["b/b3", "b/b2", "b/b1"]);
    // Agli estremi di i64 non si va oltre: si rinumera.
    let c = with_ranks(board("c", &["c1", "c2"]), &[Some(i64::MIN + 1), Some(i64::MAX)]);
    let q = waiting_queue([&c]);
    assert_eq!(after(&q, &place(&q, &[r("c", "c2")], Some(&r("c", "c1")))), ["c/c2", "c/c1"]);
    assert_eq!(after(&q, &place(&q, &[r("c", "c1")], None)), ["c/c2", "c/c1"]);
}

#[test]
fn between_spreads_the_values_and_refuses_when_they_do_not_fit() {
    assert_eq!(between(Some(0), Some(4), 3), Some(vec![1, 2, 3]));
    assert_eq!(between(Some(0), Some(3), 3), None);
    assert_eq!(between(Some(0), Some(1000), 1), Some(vec![500]));
    assert_eq!(between(None, None, 2), Some(vec![RANK_STEP, 2 * RANK_STEP]));
    assert_eq!(between(None, Some(0), 2), Some(vec![-2 * RANK_STEP, -RANK_STEP]));
    assert_eq!(between(Some(i64::MAX - 1), None, 1), None);
    assert_eq!(between(Some(i64::MIN), Some(i64::MAX), 1), Some(vec![-1]));
}

#[test]
fn the_board_array_follows_a_new_rank_among_its_queued_tasks() {
    let mut a = with_ranks(board("a", &["a1", "a2", "a3", "a4"]), &[Some(10), Some(20), Some(30), Some(40)]);
    a.task_mut("a2").unwrap().set_status(TaskStatus::Standby);
    let order = |b: &Board| b.tasks.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
    // a4 prende un rango fra a1 e a3: davanti a a3 (lo stand-by a2 non conta).
    a.task_mut("a4").unwrap().rank = Some(25);
    a.follow_rank("a4", 2).unwrap();
    assert_eq!(order(&a), ["a1", "a2", "a4", "a3"]);
    // Un rango piu' alto di tutti: in fondo.
    a.task_mut("a1").unwrap().rank = Some(99);
    a.follow_rank("a1", 3).unwrap();
    assert_eq!(order(&a), ["a2", "a4", "a3", "a1"]);
    // Solo un task in coda si riordina.
    assert!(a.follow_rank("a2", 4).unwrap_err().contains("only queued tasks can be reordered"));
    assert!(a.check_reorder("a2").is_err() && a.check_reorder("a3").is_ok());
}

#[test]
fn retry_and_release_put_the_task_at_the_back_without_a_rank() {
    let mut a = with_ranks(board("a", &["a1", "a2"]), &[Some(10), Some(20)]);
    a.hold_task("a1", 2).unwrap();
    assert_eq!(a.task("a1").unwrap().rank, Some(10), "in stand-by resta al suo posto");
    a.release_task("a1", 3).unwrap();
    assert_eq!(a.task("a1").unwrap().rank, None, "il registro gli da' il rango in fondo");
    a.task_mut("a2").unwrap().set_status(TaskStatus::Failed);
    a.retry_task("a2", false, 4).unwrap();
    assert_eq!(a.task("a2").unwrap().rank, None);
    assert_eq!(names(&waiting_queue([&a])), ["a/a1", "a/a2"]);
}
