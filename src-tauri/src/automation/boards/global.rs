//! Passata dello scheduler con la coda globale (`QueueMode::Global`): una sola
//! scelta su tutte le board (`board::schedule_global`) ogni volta che una board
//! cambia, perche' un posto liberato o un task nuovo in un progetto puo' far
//! partire un task di un altro. Con la coda per progetto resta `flush_one`.

use super::*;
use crate::board::{GlobalLane, TaskRef};
use crate::workspaces::Delivery;

/// Contesto di una board il cui workspace non esiste piu': non avvia nulla, ma
/// i suoi task in corso contano nel limite.
fn no_workspace() -> SchedCtx {
    SchedCtx { delivery: Delivery::default(), gate_open: false }
}

impl Registry {
    /// Se qualche board e' cambiata: sceglie con la coda globale (al piu'
    /// `limit` task in corso in tutto), avvia i task scelti e pubblica le board
    /// cambiate o con un task avviato.
    pub(super) fn flush_global(
        &mut self,
        limit: usize,
        now: i64,
        minute: u16,
        lookup: &dyn Fn(&str) -> Option<Workspace>,
        readiness: &ReadinessLookup,
    ) {
        let mut publish = std::mem::take(&mut self.dirty);
        if publish.is_empty() {
            return;
        }
        let mut ids: Vec<String> = self.boards.keys().cloned().collect();
        ids.sort();
        let mut contexts = Vec::with_capacity(ids.len());
        let mut workspaces = HashMap::new();
        for id in ids {
            let Some(ws) = lookup(&id) else {
                self.gates.remove(&id);
                contexts.push((id, no_workspace(), AgentGate::default()));
                continue;
            };
            let ctx =
                SchedCtx { delivery: ws.delivery, gate_open: !ws.archived && !self.schedule_blocked(&ws, minute) };
            let gate = self.refresh_gate(&ws, readiness);
            contexts.push((id.clone(), ctx, gate));
            workspaces.insert(id, ws);
        }
        let chosen: Vec<TaskRef> = {
            let lanes: Vec<GlobalLane<'_>> = contexts
                .iter()
                .filter_map(|(id, ctx, gate)| Some(GlobalLane { board: self.boards.get(id)?, ctx: *ctx, gate }))
                .collect();
            board::schedule_global(&lanes, limit)
        };
        for r in chosen {
            let Some(ws) = workspaces.get(&r.workspace_id) else {
                continue;
            };
            if self.start_chosen(ws, &r.task_id, now) && !publish.contains(&r.workspace_id) {
                publish.push(r.workspace_id);
            }
        }
        for id in publish {
            let ws = workspaces.get(&id);
            if ws.is_none() {
                self.gates.remove(&id);
            }
            self.publish_board(&id, ws, now, minute);
        }
    }
}
