//! Azioni dell'utente su un task del `Registry` (pannello Task, Tasks
//! Manager): riprova, stand-by, rilascio, segna come fatto, riordino e stop.
//! Il riordino tocca anche il rango nella coda globale (`ranks`); riprova e
//! rilascio tolgono il rango e il task va in fondo (`rank_dirty`).
//! Le regole di stato stanno in `crate::board`; qui solo gli effetti che
//! toccano il registro (progetto, tab del worker).

use crate::automation::*;
use crate::board;

impl Registry {
    /// "Riprova" (con `standby`: "Riprova in stand-by").
    pub fn retry_task(&mut self, ws: &str, id: &str, standby: bool, now: i64) -> Result<(), String> {
        self.edit(ws, |b| b.retry_task(id, standby, now))
    }

    /// "Metti in stand-by": il task in coda non parte finche' non si rilascia.
    pub fn hold_task(&mut self, ws: &str, id: &str, now: i64) -> Result<(), String> {
        self.edit(ws, |b| b.hold_task(id, now))
    }

    /// "Rilascia": il task in stand-by torna in coda, in fondo.
    pub fn release_task(&mut self, ws: &str, id: &str, now: i64) -> Result<(), String> {
        self.edit(ws, |b| b.release_task(id, now))
    }

    /// "Segna come fatto": il task fallito diventa `done` e il suo esito va al
    /// progetto, come ogni altra conclusione.
    pub fn mark_task_done(&mut self, ws: &str, id: &str, now: i64) -> Result<(), String> {
        self.edit(ws, |b| b.mark_done(id, now))?;
        self.record_marked_done(ws, id);
        Ok(())
    }

    /// Riordino nella board: prima di `before` (della stessa board) o in fondo,
    /// e allo stesso modo nella coda globale.
    pub fn move_task(&mut self, ws: &str, id: &str, before: Option<&str>, now: i64) -> Result<(), String> {
        self.edit(ws, |b| b.move_task(id, before, now))?;
        let before = before.map(|b| board::TaskRef::new(ws, b));
        self.rank_before(ws, &[id.to_string()], before.as_ref());
        Ok(())
    }

    /// "In cima": in testa alla coda della board e della coda globale.
    pub fn task_to_top(&mut self, ws: &str, id: &str, now: i64) -> Result<(), String> {
        self.edit(ws, |b| b.task_to_top(id, now))?;
        self.rank_to_top(ws, id);
        Ok(())
    }

    /// "Ferma": il task `running` fallisce e il tab del worker si chiude.
    pub fn stop_task(&mut self, ws: &str, id: &str, now: i64) -> Result<(), String> {
        let b = self.boards.get(ws).ok_or_else(|| "task not found: the board is empty".to_string())?;
        b.check_stop(id)?;
        let session = b.task(id).and_then(|t| t.session().map(str::to_string));
        if let Some(w) = session.as_deref().and_then(|s| self.workers.get_mut(s)).filter(|w| w.tab_open) {
            w.ended.get_or_insert(WorkerEnd::Closed);
            let tab = w.session.clone();
            self.touch(&tab, now);
            self.effects.push(Effect::Close { tab_id: tab, delay: Duration::ZERO });
        }
        self.fail_task(
            ws,
            id,
            None,
            board::STOPPED_NOTE,
            Failure { cause: FailCause::Other, reason: FailReason::Stopped },
            now,
        );
        Ok(())
    }
}
