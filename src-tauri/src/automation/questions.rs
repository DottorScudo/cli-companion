//! Le domande dei worker all'utente (`ask_user`): il tool e la chiusura della
//! domanda quando l'utente risponde nel terminale del worker. Lo stato della
//! domanda sta sul task (`board::TaskQuestion`) e lo scrive solo `lifecycle`.

use super::*;
use crate::board::parse_question;
use serde_json::json;

/// Una seconda domanda mentre la prima aspetta (lo legge il modello).
const QUESTION_PENDING: &str =
    "a question is already waiting for the user's answer: end your turn now, the answer will arrive in this terminal";

/// Risposta di `ask_user` (la legge il modello).
pub const ASK_USER_SENT: &str =
    "Question sent to the user. End your turn now: the answer will arrive as the user's next message in this terminal.";

/// `ask_user`: registra la domanda del worker sul suo task. Non notifica: l'utente
/// viene avvisato quando il worker finisce il turno e si mette ad aspettare.
pub(super) fn ask_user<H: Host>(
    st: &AutomationState,
    host: &H,
    session: &str,
    params: &Value,
) -> Result<Value, String> {
    let (text, options) = parse_question(params)?;
    st.run(host, |r| r.ask_user(session, text, options, now_millis()))
}

impl Registry {
    fn ask_user(&mut self, session: &str, text: String, options: Vec<String>, now: i64) -> Result<Value, String> {
        let w = self.live_worker(session)?;
        let (ws, tid) = (w.workspace_id.clone(), w.task_id.clone());
        let unassigned = || TASK_UNASSIGNED.to_string();
        let board = self.boards.get_mut(&ws).ok_or_else(unassigned)?;
        let task = board.task(&tid).filter(|t| t.is_live_for(session)).ok_or_else(unassigned)?;
        if task.pending_question().is_some() {
            return Err(QUESTION_PENDING.to_string());
        }
        let id = board.ask_question(&tid, session, text, options, now).map_err(|_| unassigned())?;
        self.mark_dirty(&ws);
        self.touch(session, now);
        Ok(json!({ "question_id": id, "message": ASK_USER_SENT }))
    }

    /// Il task del worker `session` ha una domanda in attesa di risposta.
    pub(super) fn has_pending_question(&self, session: &str) -> bool {
        let Some(w) = self.workers.get(session) else {
            return false;
        };
        let task = self.boards.get(&w.workspace_id).and_then(|b| b.task(&w.task_id));
        task.is_some_and(|t| t.is_live_for(session) && t.pending_question().is_some())
    }

    /// L'utente ha risposto direttamente nel terminale del worker in attesa: la
    /// domanda si chiude (senza testo) e il worker torna al lavoro. Un permesso
    /// in attesa (`needs_input`) non c'entra: li' l'invio approva il permesso.
    pub(super) fn close_question_answered_in_terminal(&mut self, session: &str, now: i64) {
        let Some(w) = self.workers.get(session) else {
            return;
        };
        let (ws, tid) = (w.workspace_id.clone(), w.task_id.clone());
        let Some(board) = self.boards.get_mut(&ws) else {
            return;
        };
        let Some(id) = board.task(&tid).and_then(|t| t.pending_question()).map(|q| q.id.clone()) else {
            return;
        };
        if board.answer_question(&tid, session, &id, now).is_ok() {
            self.mark_dirty(&ws);
            self.touch(session, now);
        }
    }
}
