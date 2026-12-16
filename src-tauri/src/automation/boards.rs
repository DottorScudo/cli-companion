//! Board dentro l'automazione: la parte del `Registry` che tiene le board
//! (stato puro + `Effect`) e lo scheduler che le fa avanzare. Il resto sta nei
//! sottomoduli: `lifecycle` (avvio dei task, guardiano, pulizia), `commands`
//! (comandi Tauri della UI), `session` (tool MCP delle sessioni),
//! `task_actions` (azioni dell'utente su un task), `ranks` (rango nella coda
//! globale) e `global` (passata dello scheduler con la coda globale). Git e
//! worktree sono in `worktrees`; tipi, validazione e scheduler puri in
//! `crate::board`. Il contratto e' `docs/BOARD.MD`.

use super::worktrees::{CleanupTarget, FolderKinds, StartJob};
use super::*;
use crate::board::{self, SchedCtx, SpecContext, Task, TaskSpec, TaskView};
use serde_json::json;

mod agents;
mod commands;
mod global;
mod lifecycle;
mod ranks;
mod session;
mod task_actions;

pub(super) use agents::ReadinessLookup;
pub(super) use commands::{
    board_set, proposal_decide, proposal_decide_selected, queue_move, task_action, task_create, task_move, task_update,
    task_update_check, workspace_of,
};
#[cfg(test)]
pub(super) use lifecycle::START_TIMEOUT_MS;
pub(super) use session::{check_new_tasks, list_tasks, propose_tasks, rpc_session, session_workspace, task_details};

// ---------------------------------------------------------------------------
// Registry: board
// ---------------------------------------------------------------------------

impl Registry {
    pub fn load_board(&mut self, mut board: Board) {
        self.next_rev += 1;
        board.rev = self.next_rev;
        self.boards.insert(board.workspace_id.clone(), board);
    }

    /// Vista della board del workspace (vuota se non esiste).
    pub fn board_view(&self, ws: &Workspace, minute: u16) -> BoardView {
        let blocked = self.schedule_blocked(ws, minute);
        let gate = self.gate_of(&ws.id);
        match self.boards.get(&ws.id) {
            Some(b) => b.view_with(Some(ws), blocked, &gate),
            None => Board::new(&ws.id).view_with(Some(ws), blocked, &gate),
        }
    }

    pub fn task_view(&self, ws: &str, id: &str) -> Option<TaskView> {
        self.boards.get(ws).and_then(|b| b.task_view(id, &self.gate_of(ws)))
    }

    pub(super) fn mark_dirty(&mut self, ws: &str) {
        if !self.dirty.iter().any(|d| d == ws) {
            self.dirty.push(ws.to_string());
        }
    }

    fn board_or_new(&mut self, ws: &str) -> &mut Board {
        self.boards.entry(ws.to_string()).or_insert_with(|| Board::new(ws))
    }

    /// Esegue `f` sulla board e la segna da schedulare/pubblicare se riesce.
    pub(super) fn edit<T>(&mut self, ws: &str, f: impl FnOnce(&mut Board) -> Result<T, String>) -> Result<T, String> {
        let out = f(self.board_or_new(ws))?;
        self.mark_dirty(ws);
        Ok(out)
    }

    /// Id libero per un task creato a mano dal titolo.
    pub fn free_id(&self, ws: &str, title: &str) -> String {
        let board = self.boards.get(ws);
        board::id_from_title(title, &|id| board.is_some_and(|b| b.id_taken(id)))
    }

    /// Task creato a mano.
    pub fn create_task(&mut self, ws: &str, spec: TaskSpec, ctx: SpecContext<'_>, now: i64) -> Result<String, String> {
        self.edit(ws, |b| b.create_task(spec, ctx, now))
    }

    /// Segna `no_git` sui task `queued` o `standby` (appena accettati in
    /// stand-by) la cui cartella e' stata appena controllata (`ensure_repos`):
    /// lo scheduler, che gira dopo, lo legge.
    pub(in crate::automation) fn note_no_git(&mut self, ws: &str, kinds: &FolderKinds) {
        let Some(b) = self.boards.get_mut(ws) else {
            return;
        };
        let mut changed = false;
        for t in b.tasks.iter_mut().filter(|t| t.status().is_waiting()) {
            let key = board::repo_key(t.repo.as_deref());
            if let Some((_, no_git)) = kinds.iter().find(|(k, _)| *k == key) {
                changed |= std::mem::replace(&mut t.no_git, *no_git) != *no_git;
            }
        }
        if changed {
            self.mark_dirty(ws);
        }
    }

    /// Nuova proposta (dell'Intake, o del revisore o del pianificatore di
    /// `source_task`): ritorna l'id. Un pianificatore propone una volta sola.
    pub fn propose(
        &mut self,
        ws: &str,
        source_tab: &str,
        source_task: Option<String>,
        specs: Vec<TaskSpec>,
        ctx: SpecContext<'_>,
        now: i64,
    ) -> Result<String, String> {
        self.check_planner_can_propose(source_tab)?;
        self.next_proposal += 1;
        let id = format!("p-{now}-{}", self.next_proposal);
        self.edit(ws, |b| b.add_proposal(id.clone(), source_tab, source_task, specs, ctx, now))?;
        self.note_planner_proposal(source_tab);
        Ok(id)
    }

    /// Correzioni di un revisore: entrano subito in coda (`Board::queue_review_fixes`),
    /// senza proposta, e l'utente ne e' avvisato con una notifica `fixes`.
    /// `proposal` = task e `blocks` del revisore.
    pub fn queue_review_fixes(
        &mut self,
        ws: &str,
        tab: &str,
        review_id: &str,
        proposal: (Vec<TaskSpec>, Vec<String>),
        ctx: SpecContext<'_>,
        now: i64,
    ) -> Result<board::ReviewFixes, String> {
        let (specs, blocks) = proposal;
        let out = self.edit(ws, |b| b.queue_review_fixes(review_id, specs, &blocks, ctx, now))?;
        // Anche nella coda globale subito prima del primo task in coda del progetto.
        let before = out.before.as_deref().map(|id| board::TaskRef::new(ws, id));
        self.rank_before(ws, &out.tasks, before.as_ref());
        self.notify_fixes(ws, review_id, tab, &out);
        Ok(out)
    }

    /// Task di una proposta pendente che si accettano (per verificarne i
    /// repository): tutti, o solo quelli di `task_ids`.
    pub fn proposal_specs(&self, ws: &str, id: &str, task_ids: Option<&[String]>) -> Result<Vec<TaskSpec>, String> {
        self.boards.get(ws).ok_or_else(|| format!("proposal not found: {id}"))?.selected_specs(id, task_ids)
    }

    /// La proposta pendente `id` di `ws`, per `get_proposal`.
    pub fn pending_proposal(&self, ws: &str, id: &str) -> Result<board::Proposal, String> {
        self.boards.get(ws).ok_or_else(|| format!("proposal not found: {id}"))?.proposal(id).cloned()
    }

    /// Sostituisce i task di una proposta pendente (`Board::update_proposal`).
    pub fn update_proposal(
        &mut self,
        ws: &str,
        id: &str,
        specs: Vec<TaskSpec>,
        ctx: SpecContext<'_>,
        now: i64,
    ) -> Result<(), String> {
        self.edit(ws, |b| b.update_proposal(id, specs, ctx, now))
    }

    /// Accetta (come dice `how`: tutta o una scelta, in coda o in stand-by) o scarta la proposta `id`.
    pub fn decide_proposal(
        &mut self,
        ws: &str,
        id: &str,
        accept: bool,
        how: board::Acceptance<'_>,
        ctx: SpecContext<'_>,
        now: i64,
    ) -> Result<(), String> {
        self.edit(ws, |b| {
            if accept {
                b.accept_selected(id, how, ctx, now).map(|_| ())
            } else {
                b.discard_proposal(id, now)
            }
        })
    }

    pub fn update_task(
        &mut self,
        ws: &str,
        id: &str,
        patch: &Value,
        ctx: SpecContext<'_>,
        now: i64,
    ) -> Result<(), String> {
        self.edit(ws, |b| b.update_task(id, patch, ctx, now))
    }

    /// Prova `update_task` su una copia della board: l'errore che darebbe, senza cambiare nulla.
    pub fn check_task_update(
        &self,
        ws: &str,
        id: &str,
        patch: &Value,
        ctx: SpecContext<'_>,
        now: i64,
    ) -> Result<(), String> {
        let board = self.boards.get(ws).ok_or_else(|| format!("task not found: {id}"))?;
        board.clone().update_task(id, patch, ctx, now)
    }

    /// Toglie un task; se aveva un worktree lo fa ripulire.
    pub fn delete_task(&mut self, ws: &str, id: &str, now: i64) -> Result<(), String> {
        let removed = self.edit(ws, |b| b.delete_task(id, now))?;
        self.queue_cleanups(ws, vec![removed], None);
        Ok(())
    }

    /// Toglie un task e quelli che ne dipendono (tutto o niente); fa ripulire i worktree.
    pub fn delete_task_cascade(&mut self, ws: &str, id: &str, now: i64) -> Result<(), String> {
        let removed = self.edit(ws, |b| b.delete_with_dependents(id, now))?;
        self.queue_cleanups(ws, removed, None);
        Ok(())
    }

    /// Mette in coda la pulizia del worktree di ogni task tolto. `workspace`:
    /// copia del workspace quando non e' piu' nello store.
    fn queue_cleanups(&mut self, ws: &str, removed: Vec<Task>, workspace: Option<&Workspace>) {
        let mut effects = Vec::new();
        for task in removed {
            if let Some(target) = CleanupTarget::for_task(ws, task) {
                let target = match workspace {
                    Some(w) => target.with_workspace(w),
                    None => target,
                };
                effects.push(Effect::Cleanup(Box::new(target)));
            }
        }
        self.effects.extend(effects);
    }

    pub fn set_board(
        &mut self,
        ws: &str,
        max_parallel: Option<u8>,
        paused: Option<bool>,
        now: i64,
    ) -> Result<(), String> {
        if max_parallel.is_none() && paused.is_none() {
            return Err("nothing to change: pass max_parallel and/or paused".to_string());
        }
        if let Some(m) = max_parallel {
            board::parse_max_parallel(&json!(m))?;
        }
        self.edit(ws, |b| {
            if let Some(m) = max_parallel {
                b.max_parallel = m;
            }
            if let Some(p) = paused {
                b.paused = p;
            }
            b.updated_at = now;
            Ok(())
        })
    }

    /// Il workspace `ws` e' stato rimosso: via la sua board, e i worktree dei
    /// suoi task vanno ripuliti (con la copia del workspace: lo store non lo
    /// ha piu').
    pub fn remove_board(&mut self, ws: &Workspace) {
        self.cancel_e2e(&ws.id, None);
        self.gates.remove(&ws.id);
        if let Some(board) = self.boards.remove(&ws.id) {
            self.dirty.retain(|d| *d != ws.id);
            self.next_rev += 1;
            self.effects.push(Effect::DeleteBoard(ws.id.clone(), self.next_rev));
            self.queue_cleanups(&ws.id, board.tasks.clone(), Some(ws));
        }
    }

    // --- scheduler ---

    /// Schedula e pubblica le board modificate. `lookup` risolve i workspace
    /// (senza, nulla parte); `minute`: ora locale di `now`, per il gate delle
    /// fasce calcolato adesso e non al giro del timer (fino a 30 s fa);
    /// `readiness`: prontezza nota degli agenti (non bloccante), per il gate degli
    /// agenti.
    ///
    /// I task in attesa nuovi o rimessi in fondo ricevono il rango; poi, con la
    /// coda per progetto, ogni board cambiata sceglie da se', con quella
    /// globale una passata unica su tutte (`flush_global`).
    pub fn flush_boards(
        &mut self,
        now: i64,
        minute: u16,
        lookup: &dyn Fn(&str) -> Option<Workspace>,
        readiness: &ReadinessLookup,
    ) {
        self.rank_dirty();
        match self.auto.sched.global_limit() {
            Some(limit) => self.flush_global(limit, now, minute, lookup, readiness),
            None => {
                for ws_id in std::mem::take(&mut self.dirty) {
                    self.flush_one(&ws_id, now, minute, lookup, readiness);
                }
            }
        }
        self.update_awake();
    }

    fn flush_one(
        &mut self,
        ws_id: &str,
        now: i64,
        minute: u16,
        lookup: &dyn Fn(&str) -> Option<Workspace>,
        readiness: &ReadinessLookup,
    ) {
        let Some(ws) = lookup(ws_id) else {
            self.gates.remove(ws_id);
            return self.publish_board(ws_id, None, now, minute);
        };
        // Archiviato: congelato. Fuori fascia (se il workspace le usa): nessun avvio.
        let ctx = SchedCtx { delivery: ws.delivery, gate_open: !ws.archived && !self.schedule_blocked(&ws, minute) };
        let gate = self.refresh_gate(&ws, readiness);
        let Some(b) = self.boards.get(ws_id) else {
            return;
        };
        for id in board::schedule(b, &ctx, &gate) {
            self.start_chosen(&ws, &id, now);
        }
        self.publish_board(ws_id, Some(&ws), now, minute);
    }

    /// Avvia il task `id` scelto dallo scheduler: subito `running` (un'altra
    /// esecuzione non lo sceglie due volte) e l'effetto che lo prepara.
    /// `false` se non e' partito.
    fn start_chosen(&mut self, ws: &Workspace, id: &str, now: i64) -> bool {
        let Some(b) = self.boards.get_mut(&ws.id) else {
            return false;
        };
        if b.start_task(id, now).is_err() {
            return false;
        }
        let Some(task) = b.task(id).cloned() else {
            return false;
        };
        let job = StartJob { ws: ws.clone(), attempt: task.attempts(), task };
        self.effects.push(Effect::StartTask(Box::new(job)));
        true
    }

    /// Ogni pubblicazione e' una modifica della vista: nuova revisione.
    fn publish_board(&mut self, ws_id: &str, ws: Option<&Workspace>, now: i64, minute: u16) {
        let blocked = ws.is_some_and(|w| self.schedule_blocked(w, minute));
        let gate = self.gate_of(ws_id);
        self.next_rev += 1;
        let Some(b) = self.boards.get_mut(ws_id) else {
            return;
        };
        b.rev = self.next_rev;
        b.updated_at = now;
        // L'archivio prima della board salvata senza quei task: se l'app
        // cade in mezzo restano nel file della board (e nell'archivio, due volte).
        let archived = b.take_archivable();
        let view = b.view_with(ws, blocked, &gate);
        let published = Effect::Publish(Box::new(b.clone()), Box::new(view));
        if !archived.is_empty() {
            self.effects.push(Effect::Archive { ws_id: ws_id.to_string(), tasks: archived });
        }
        self.effects.push(published);
    }

    /// L'archivio ha rifiutato questi task, gia' tolti dalla board: li
    /// rimette in fondo, se la board esiste ancora e non li ha gia'. Non segna
    /// la board modificata (niente giro di ripubblicazione): ci riprova la
    /// prossima modifica vera, che li archivia di nuovo.
    pub(super) fn restore_unarchived(&mut self, ws: &str, tasks: Vec<Task>) {
        let Some(b) = self.boards.get_mut(ws) else {
            return;
        };
        b.restore_archived(tasks);
    }
}
