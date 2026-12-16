//! Scheduler: sceglie i task da avviare. Funzione pura, il contesto
//! (consegna, fascia oraria) lo fornisce chi chiama. Le regole di una board
//! (posti, repository occupati, agenti non pronti) stanno in `Lane`, che usa
//! anche la coda globale (`global_queue`).

use super::{repo_key, AgentGate, Board, Task, TaskStatus};
use crate::workspaces::Delivery;
use std::collections::HashSet;

/// Contesto dello scheduler (lo fornisce chi chiama: il nucleo non conosce
/// i workspace).
#[derive(Debug, Clone, Copy)]
pub struct SchedCtx {
    pub delivery: Delivery,
    /// Falso quando il workspace e' archiviato o usa le fasce ed e' fuori fascia.
    pub gate_open: bool,
}

/// I posti di una board durante una passata dello scheduler: task in corso
/// (piu' quelli appena scelti) e repository occupati.
///
/// In modalita' parallela (worktree) fino a `max_parallel` running nella
/// board; altrimenti un solo running per repository, comunque entro
/// `max_parallel` (un task `isolated`, nel suo worktree, non occupa il
/// repository). Un task `no_git` lavora sul posto nella cartella: anche in
/// parallelo due task della stessa cartella non girano insieme. I task il cui
/// agente non e' pronto (`gate`) restano in coda e non occupano ne' il
/// repository ne' un posto: ne partono altri.
pub(super) struct Lane<'a> {
    board: &'a Board,
    gate: &'a AgentGate,
    parallel: bool,
    /// Il workspace puo' avviare (board non in pausa, fascia aperta, non archiviato).
    open: bool,
    running: usize,
    busy: HashSet<String>,
}

impl<'a> Lane<'a> {
    pub(super) fn new(board: &'a Board, ctx: &SchedCtx, gate: &'a AgentGate) -> Lane<'a> {
        let mut busy = HashSet::new();
        let mut running = 0usize;
        for t in board.tasks.iter().filter(|t| t.status() == TaskStatus::Running) {
            running += 1;
            if !t.kind.isolated() {
                busy.insert(repo_key(t.repo.as_deref()));
            }
        }
        Lane { board, gate, parallel: ctx.delivery.worktrees(), open: !board.paused && ctx.gate_open, running, busy }
    }

    pub(super) fn board(&self) -> &'a Board {
        self.board
    }

    /// Task in corso, compresi quelli scelti in questa passata.
    pub(super) fn running(&self) -> usize {
        self.running
    }

    /// Nessun altro task di questa board puo' partire adesso.
    pub(super) fn closed(&self) -> bool {
        !self.open || self.running >= self.board.max_parallel as usize
    }

    /// I task `queued` con le dipendenze concluse, in ordine di coda.
    pub(super) fn candidates(&self) -> impl Iterator<Item = &'a Task> + 'a {
        let board = self.board;
        board.tasks.iter().filter(move |t| t.status() == TaskStatus::Queued && board.deps_done(t))
    }

    /// Prova a dare un posto a `t` (un candidato di questa board): `false` se il
    /// suo agente non e' pronto o il suo repository e' occupato. Non guarda
    /// `closed`, che chi chiama controlla prima.
    pub(super) fn admit(&mut self, t: &Task) -> bool {
        if self.gate.is_blocked(&t.agent) {
            return false;
        }
        let exclusive = !self.parallel || t.no_git;
        if exclusive && !t.kind.isolated() && !self.busy.insert(repo_key(t.repo.as_deref())) {
            return false;
        }
        self.running += 1;
        true
    }
}

/// Id dei task da avviare ora nella board, in ordine di coda (modalita' della
/// coda "per progetto"). Funzione pura; le regole sono quelle di `Lane`.
pub fn schedule(board: &Board, ctx: &SchedCtx, gate: &AgentGate) -> Vec<String> {
    let mut lane = Lane::new(board, ctx, gate);
    let mut chosen = Vec::new();
    for t in lane.candidates() {
        if lane.closed() {
            break;
        }
        if lane.admit(t) {
            chosen.push(t.id.clone());
        }
    }
    chosen
}
