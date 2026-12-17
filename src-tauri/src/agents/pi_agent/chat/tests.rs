//! Test della chat di Pi: protocollo, mappatura, ponte e sessione. I frame sono
//! quelli che l'estensione (`extension.ts`) costruisce dagli eventi documentati
//! di Pi 1.6 (`docs/json.md`, `docs/extensions.md`) e dal formato delle sessioni
//! (`docs/session-format.md`), scritti a mano: nessun modello e' stato chiamato.

use super::frame::PiFrame;
use super::mapping::Mirror;
use crate::chat::{ChatEvent, ChatItem};
use serde_json::Value;
use std::time::{Duration, Instant};

mod mapping;
mod protocol;
mod relay;
mod session;

/// Il frame di un JSON (deve leggersi).
fn frame(value: Value) -> PiFrame {
    PiFrame::parse(&value.to_string()).unwrap_or_else(|| panic!("frame non letto: {value}"))
}

/// Applica i frame in ordine e raccoglie gli eventi.
fn apply_all(mirror: &mut Mirror, frames: &[Value]) -> Vec<ChatEvent> {
    frames.iter().flat_map(|value| mirror.apply(frame(value.clone()))).collect()
}

/// Gli elementi degli upsert, in ordine.
fn upserts(events: &[ChatEvent]) -> Vec<&ChatItem> {
    events
        .iter()
        .filter_map(|event| match event {
            ChatEvent::Upsert { item } => Some(item),
            _ => None,
        })
        .collect()
}

/// L'ultimo upsert dell'elemento `id`.
fn last<'a>(events: &'a [ChatEvent], id: &str) -> &'a ChatItem {
    upserts(events).into_iter().rev().find(|item| item.id() == id).unwrap_or_else(|| panic!("manca {id}"))
}

/// Aspetta che `done` diventi vero (al massimo qualche secondo).
fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "tempo scaduto: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
