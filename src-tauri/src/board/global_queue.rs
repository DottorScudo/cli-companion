//! Scheduler della coda globale (contratto: `docs/BOARD.MD`, "Coda globale"):
//! una passata unica su tutte le board, nell'ordine dei ranghi (`rank`), con
//! un limite di task in corso per tutta l'app. Funzione pura: board, contesto
//! e gate dei workspace li fornisce chi chiama.

use super::rank::{order_key, TaskRef};
use super::scheduler::Lane;
use super::{AgentGate, Board, SchedCtx};

/// Una board vista dalla passata globale, con il contesto e il gate degli
/// agenti del suo workspace.
pub struct GlobalLane<'a> {
    pub board: &'a Board,
    pub ctx: SchedCtx,
    pub gate: &'a AgentGate,
}

/// I task da avviare ora con la coda globale, in ordine di rango.
///
/// Candidati: i task `queued` con le dipendenze concluse di tutte le board. Si
/// prende il primo per rango che puo' partire, saltando quelli fermi per la
/// loro board (in pausa, fuori fascia, archiviata, `max_parallel` raggiunto,
/// repository occupato, agente non pronto: le regole di `Lane`), finche' i
/// task in corso di tutte le board, anche quelli partiti prima, sono meno di
/// `limit`. L'ordine di `lanes` decide solo le parita' di rango.
pub fn schedule_global(lanes: &[GlobalLane<'_>], limit: usize) -> Vec<TaskRef> {
    let mut slots: Vec<Lane<'_>> = lanes.iter().map(|l| Lane::new(l.board, &l.ctx, l.gate)).collect();
    let mut running: usize = slots.iter().map(Lane::running).sum();
    let mut candidates: Vec<_> = slots
        .iter()
        .enumerate()
        .flat_map(|(b, lane)| lane.candidates().enumerate().map(move |(pos, t)| (order_key(t.rank, b, pos), b, t)))
        .collect();
    candidates.sort_by_key(|(key, _, _)| *key);
    let mut chosen = Vec::new();
    for (_, b, t) in candidates {
        if running >= limit {
            break;
        }
        let lane = &mut slots[b];
        if lane.closed() || !lane.admit(t) {
            continue;
        }
        running += 1;
        chosen.push(TaskRef::new(&lane.board().workspace_id, &t.id));
    }
    chosen
}

#[cfg(test)]
mod tests;
