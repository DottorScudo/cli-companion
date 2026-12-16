//! La storia di un thread e la scelta del thread da seguire. Logica pura e
//! tollerante: un turno o un elemento che non si capisce si salta, mai un errore.
//!
//! La storia viene da `thread/turns/list` (turni con tutti gli elementi) e,
//! se quel metodo non c'e', da `thread/read` con i turni (che il server
//! dichiara deprecato ma funziona). In coda a ogni turno finito c'e' il suo
//! `TurnEnd`, come per la chat in diretta; i consumi dei turni passati non si
//! conoscono.

use super::items::chat_item;
use super::wire::{is_safe_id, str_of};
use crate::chat::{ChatItem, NoticeLevel, TurnOutcome};
use serde_json::Value;

/// Turni chiesti al server: quelli piu' recenti.
pub(super) const HISTORY_TURNS: u32 = 50;

/// La storia da mostrare e il turno ancora in corso, se c'e'.
#[derive(Debug, PartialEq)]
pub(super) struct History {
    pub items: Vec<ChatItem>,
    pub active_turn: Option<String>,
}

/// I turni dalla risposta di `thread/turns/list` chiesta dal piu' recente:
/// si rimettono dal piu' vecchio.
pub(super) fn turns_from_list(reply: &Value) -> Vec<Value> {
    let mut turns: Vec<Value> = reply.get("data").and_then(Value::as_array).cloned().unwrap_or_default();
    turns.reverse();
    turns
}

/// I turni dalla risposta di `thread/read` con i turni (gia' dal piu' vecchio).
pub(super) fn turns_from_read(reply: &Value) -> Vec<Value> {
    reply.get("thread").and_then(|thread| thread.get("turns")).and_then(Value::as_array).cloned().unwrap_or_default()
}

/// Gli elementi della chat per `turns` (dal piu' vecchio). `cwd` serve a
/// mostrare i percorsi dei file relativi alla cartella di lavoro.
pub(super) fn history_from_turns(turns: &[Value], cwd: Option<&str>) -> History {
    let items = turns.iter().flat_map(|turn| turn_items(turn, cwd)).collect();
    let active_turn = turns
        .last()
        .filter(|turn| str_of(turn, "status") == Some("inProgress"))
        .and_then(|turn| str_of(turn, "id"))
        .map(str::to_string);
    History { items, active_turn }
}

fn turn_items(turn: &Value, cwd: Option<&str>) -> Vec<ChatItem> {
    let mut items: Vec<ChatItem> = turn
        .get("items")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(|item| chat_item(item, false, cwd)).collect())
        .unwrap_or_default();
    let Some(id) = str_of(turn, "id") else { return items };
    let outcome = match str_of(turn, "status") {
        Some("completed") => TurnOutcome::Ok,
        Some("interrupted") => TurnOutcome::Interrupted,
        Some("failed") => TurnOutcome::Failed,
        // Un turno in corso non e' finito: niente `TurnEnd`.
        _ => return items,
    };
    if outcome == TurnOutcome::Failed {
        if let Some(message) = turn.get("error").and_then(|error| str_of(error, "message")) {
            items.push(ChatItem::Notice {
                id: format!("error:{id}"),
                level: NoticeLevel::Error,
                text: message.to_string(),
            });
        }
    }
    items.push(ChatItem::TurnEnd { id: format!("turn:{id}"), outcome, usage: None });
    items
}

/// Un thread che la chat potrebbe seguire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Candidate {
    pub id: String,
    pub cwd: Option<String>,
    /// Ultimo aggiornamento (secondi): il piu' recente vince.
    pub updated_at: i64,
}

/// Il candidato descritto da un `Thread` (da `thread/started` o `thread/read`).
/// I thread dei sotto-agenti (hanno un genitore) e quelli effimeri (compiti
/// interni, come il titolo) non sono la conversazione del tab.
pub(super) fn candidate_of(thread: &Value) -> Option<Candidate> {
    let id = str_of(thread, "id").filter(|id| is_safe_id(id))?;
    let is_child = thread.get("parentThreadId").is_some_and(|parent| !parent.is_null());
    let ephemeral = thread.get("ephemeral").and_then(Value::as_bool).unwrap_or(false);
    if is_child || ephemeral {
        return None;
    }
    Some(Candidate {
        id: id.to_string(),
        cwd: str_of(thread, "cwd").map(str::to_string),
        updated_at: thread.get("updatedAt").and_then(Value::as_i64).unwrap_or(0),
    })
}

/// Il thread da seguire fra quelli caricati nel server: quello che la riga di
/// avvio ha chiesto (una ripresa), altrimenti il piu' recente.
pub(super) fn pick_thread<'a>(candidates: &'a [Candidate], requested: Option<&str>) -> Option<&'a Candidate> {
    requested
        .and_then(|id| candidates.iter().find(|candidate| candidate.id == id))
        .or_else(|| candidates.iter().max_by_key(|candidate| candidate.updated_at))
}
