//! Rango dei task nella coda globale (contratto: `docs/BOARD.MD`, "Coda
//! globale"). I task in attesa (`queued` e `standby`) di tutte le board formano
//! una sola coda ordinata per `Task::rank`; la modalita' "globale" la esegue in
//! quest'ordine, quella "per progetto" la ignora ma il rango si tiene sempre,
//! cosi' l'ordine esiste gia' quando si cambia modalita'.
//!
//! Parte PURA: l'ordine della coda e i piani dei ranghi da scrivere. Chi
//! possiede tutte le board (`automation`) li applica. I ranghi sono interi con
//! un passo largo (`RANK_STEP`): mettere un task fra due vicini prende un valore
//! nel mezzo, e solo quando lo spazio finisce si rinumera tutta la coda.

use super::Board;

/// Distanza fra due ranghi consecutivi assegnati da zero (in fondo, in cima o
/// rinumerando): lascia spazio per molti inserimenti nel mezzo.
pub const RANK_STEP: i64 = 1024;

/// Un task fuori dalla sua board: gli id dei task sono unici solo dentro una board.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TaskRef {
    pub workspace_id: String,
    pub task_id: String,
}

impl TaskRef {
    pub fn new(workspace_id: &str, task_id: &str) -> TaskRef {
        TaskRef { workspace_id: workspace_id.to_string(), task_id: task_id.to_string() }
    }
}

/// Un task in attesa nella coda globale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueEntry {
    pub task: TaskRef,
    pub rank: Option<i64>,
}

/// Ranghi da scrivere, uno per task.
pub type RankPlan = Vec<(TaskRef, i64)>;

/// Chiave d'ordine della coda globale: il rango; i task senza rango dopo tutti
/// gli altri; a parita', l'ordine delle board e poi la posizione nella board.
pub(super) fn order_key(rank: Option<i64>, board: usize, pos: usize) -> (bool, i64, usize, usize) {
    (rank.is_none(), rank.unwrap_or(0), board, pos)
}

/// La coda globale: i task `queued` e `standby` di `boards` (nell'ordine dato,
/// che decide le parita'), ordinati con `order_key`.
pub fn waiting_queue<'a>(boards: impl IntoIterator<Item = &'a Board>) -> Vec<QueueEntry> {
    let mut keyed: Vec<_> = boards
        .into_iter()
        .enumerate()
        .flat_map(|(b, board)| {
            board.tasks.iter().enumerate().filter(|(_, t)| t.status().is_waiting()).map(move |(pos, t)| {
                let entry = QueueEntry { task: TaskRef::new(&board.workspace_id, &t.id), rank: t.rank };
                (order_key(t.rank, b, pos), entry)
            })
        })
        .collect();
    keyed.sort_by_key(|(key, _)| *key);
    keyed.into_iter().map(|(_, e)| e).collect()
}

/// I ranghi dei task senza rango: in fondo alla coda, nell'ordine della coda
/// (per i task senza rango: board, poi posizione). Vuoto se tutti ce l'hanno.
pub fn rank_unranked(queue: &[QueueEntry]) -> RankPlan {
    let mut last = queue.iter().filter_map(|e| e.rank).max();
    let mut plan = RankPlan::new();
    for e in queue.iter().filter(|e| e.rank.is_none()) {
        let rank = match last {
            Some(r) => r.saturating_add(RANK_STEP),
            None => RANK_STEP,
        };
        last = Some(rank);
        plan.push((e.task.clone(), rank));
    }
    plan
}

/// I ranghi che mettono `moving` (in quest'ordine) subito prima di `before`
/// nella coda `queue`; `None`, o un `before` che non e' in coda (o che si
/// sposta), = in fondo. Prende i valori fra i due vicini; se non c'e' spazio
/// (o un vicino non ha rango) rinumera tutta la coda, e il piano contiene
/// allora ogni rango che cambia.
pub fn place(queue: &[QueueEntry], moving: &[TaskRef], before: Option<&TaskRef>) -> RankPlan {
    if moving.is_empty() {
        return RankPlan::new();
    }
    let rest: Vec<&QueueEntry> = queue.iter().filter(|e| !moving.contains(&e.task)).collect();
    let at = before.and_then(|b| rest.iter().position(|e| e.task == *b)).unwrap_or(rest.len());
    let lo = at.checked_sub(1).map(|i| rest[i].rank);
    let hi = rest.get(at).map(|e| e.rank);
    let room = match (lo, hi) {
        (Some(None), _) | (_, Some(None)) => None,
        (lo, hi) => between(lo.flatten(), hi.flatten(), moving.len()),
    };
    if let Some(ranks) = room {
        return moving.iter().cloned().zip(ranks).collect();
    }
    let order = rest[..at]
        .iter()
        .map(|e| (&e.task, e.rank))
        .chain(moving.iter().map(|m| (m, queue.iter().find(|e| e.task == *m).and_then(|e| e.rank))))
        .chain(rest[at..].iter().map(|e| (&e.task, e.rank)));
    renumber(order)
}

/// `count` ranghi crescenti strettamente fra `lo` e `hi` (estremi esclusi;
/// `None` = nessun vicino da quella parte), o `None` se non ci stanno.
fn between(lo: Option<i64>, hi: Option<i64>, count: usize) -> Option<Vec<i64>> {
    let n = i64::try_from(count).ok()?;
    match (lo, hi) {
        (None, None) => (1..=n).map(|i| RANK_STEP.checked_mul(i)).collect(),
        (Some(l), None) => (1..=n).map(|i| RANK_STEP.checked_mul(i).and_then(|d| l.checked_add(d))).collect(),
        (None, Some(h)) => (0..n).rev().map(|i| RANK_STEP.checked_mul(i + 1).and_then(|d| h.checked_sub(d))).collect(),
        (Some(l), Some(h)) => {
            let gap = i128::from(h) - i128::from(l);
            let slots = i128::from(n) + 1;
            if gap < slots {
                return None;
            }
            // Distribuiti in modo uniforme: con `gap >= n + 1` sono distinti e dentro l'intervallo.
            (1..=n).map(|i| i64::try_from(i128::from(l) + gap * i128::from(i) / slots).ok()).collect()
        }
    }
}

/// Rinumera la coda `order` (task e rango attuale) da `RANK_STEP` con passo
/// `RANK_STEP`: il piano contiene solo i ranghi che cambiano.
fn renumber<'a>(order: impl Iterator<Item = (&'a TaskRef, Option<i64>)>) -> RankPlan {
    order
        .zip(1i64..)
        .map(|((task, current), i)| (task, current, i.saturating_mul(RANK_STEP)))
        .filter(|(_, current, rank)| *current != Some(*rank))
        .map(|(task, _, rank)| (task.clone(), rank))
        .collect()
}

#[cfg(test)]
mod tests;
