//! Rango dei task nella coda globale dentro il registro, l'unico che vede
//! tutte le board: i piani puri di `crate::board` (`rank_unranked`, `place`)
//! applicati ai task. Il rango si tiene in ogni modalita' della coda; chi
//! cambia un rango segna la board da salvare.

use super::*;
use crate::board::{QueueEntry, RankPlan, TaskRef};

impl Registry {
    /// Le board dei workspace in `order`, poi le altre per id: l'ordine che
    /// decide le parita' (e i task senza rango) della coda globale.
    pub(super) fn boards_in(&self, order: &[String]) -> Vec<&Board> {
        let mut rest: Vec<&Board> = self.boards.values().filter(|b| !order.contains(&b.workspace_id)).collect();
        rest.sort_by(|a, b| a.workspace_id.cmp(&b.workspace_id));
        order.iter().filter_map(|id| self.boards.get(id)).chain(rest).collect()
    }

    fn global_queue(&self) -> Vec<QueueEntry> {
        board::waiting_queue(self.boards_in(&[]))
    }

    /// Scrive i ranghi del piano; ritorna i workspace le cui board sono cambiate.
    fn write_ranks(&mut self, plan: RankPlan) -> Vec<String> {
        let mut changed: Vec<String> = Vec::new();
        for (r, rank) in plan {
            let Some(t) = self.boards.get_mut(&r.workspace_id).and_then(|b| b.task_mut(&r.task_id)) else {
                continue;
            };
            if t.rank != Some(rank) {
                t.rank = Some(rank);
                if !changed.contains(&r.workspace_id) {
                    changed.push(r.workspace_id);
                }
            }
        }
        changed
    }

    /// Scrive i ranghi del piano e segna da salvare (e da schedulare) le board che cambiano.
    fn apply_ranks(&mut self, plan: RankPlan) {
        for ws in self.write_ranks(plan) {
            self.mark_dirty(&ws);
        }
    }

    /// I ranghi dei task in attesa che non l'hanno: in fondo alla coda globale,
    /// nell'ordine dei workspace `order` e poi dell'array.
    fn unranked_plan(&self, order: &[String]) -> RankPlan {
        board::rank_unranked(&board::waiting_queue(self.boards_in(order)))
    }

    /// Avvio, con le board appena caricate: i task in attesa senza rango (file
    /// precedenti alla coda globale) lo ricevono nell'ordine della sidebar
    /// (`order`), poi dell'array. Non segna le board: lo scheduler non deve
    /// partire prima di `frontend_ready`; il primo giro del timer le segna tutte
    /// e le salva allora.
    pub fn rank_unranked(&mut self, order: &[String]) {
        let plan = self.unranked_plan(order);
        self.write_ranks(plan);
    }

    /// I task in attesa senza rango delle board modificate (nuovi, riprovati,
    /// rilasciati) vanno in fondo alla coda globale.
    pub(super) fn rank_dirty(&mut self) {
        let unranked = self.dirty.iter().any(|ws| {
            self.boards.get(ws).is_some_and(|b| b.tasks.iter().any(|t| t.rank.is_none() && t.status().is_waiting()))
        });
        if unranked {
            let plan = self.unranked_plan(&self.dirty.clone());
            self.apply_ranks(plan);
        }
    }

    /// I task `moving` della board `ws`, in quest'ordine, subito prima di
    /// `before` nella coda globale (`None` = in fondo).
    pub(super) fn rank_before(&mut self, ws: &str, moving: &[String], before: Option<&TaskRef>) {
        let moving: Vec<TaskRef> = moving.iter().map(|id| TaskRef::new(ws, id)).collect();
        let plan = board::place(&self.global_queue(), &moving, before);
        self.apply_ranks(plan);
    }

    /// Il task `id` di `ws` in cima alla coda globale.
    pub(super) fn rank_to_top(&mut self, ws: &str, id: &str) {
        let me = TaskRef::new(ws, id);
        let queue = self.global_queue();
        let first = queue.iter().map(|e| &e.task).find(|t| **t != me);
        let plan = board::place(&queue, std::slice::from_ref(&me), first);
        self.apply_ranks(plan);
    }

    /// Riordino nella coda globale: il `queued` `id` di `ws` va subito prima di
    /// `before` (un altro `queued`, di qualunque workspace), o in fondo. Nella
    /// stessa board e' `move_task`; fra due board cambia il rango e l'array
    /// della board di `id` lo segue (`Board::follow_rank`).
    pub fn move_task_global(&mut self, ws: &str, id: &str, before: Option<&TaskRef>, now: i64) -> Result<(), String> {
        let Some(before) = before.filter(|b| b.workspace_id != ws) else {
            return self.move_task(ws, id, before.map(|b| b.task_id.as_str()), now);
        };
        let not_found = |id: &str| format!("task not found: {id}");
        self.boards.get(ws).ok_or_else(|| not_found(id))?.check_reorder(id)?;
        let target = self.boards.get(&before.workspace_id).ok_or_else(|| not_found(&before.task_id))?;
        target.check_reorder(&before.task_id).map_err(|_| {
            format!("task '{}' is not queued: a task can only be placed before a queued task", before.task_id)
        })?;
        self.rank_before(ws, &[id.to_string()], Some(before));
        self.edit(ws, |b| b.follow_rank(id, now))
    }
}
