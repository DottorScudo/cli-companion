//! Il formato dei messaggi del server di OpenCode, letto con tolleranza.
//!
//! L'API HTTP si dichiara "Experimental": nomi di campo e forma di una
//! risposta possono cambiare. Per questo tutto cio' che l'adattatore sa dei
//! nomi dei campi sta in questo file e nei suoi chiamanti passa da questi
//! accessori, che provano piu' nomi, ignorano cio' che non conoscono e non
//! falliscono mai: un campo che manca lascia l'elemento piu' povero, non rotto.
//!
//! I nomi derivano dall'esperimento 7.1 di `docs/analisi/chat-unificata.md`
//! (OpenCode 2.4.0) e dal plugin (`plugin.ts`, che legge `event.type` e
//! `event.data`). Per registrare i flussi veri vedi `CLI_COMPANION_OPENCODE_SSE_LOG`
//! in `session.rs`.

use super::sse::SseEvent;
use serde_json::Value;

/// Un evento del server: il tipo (`session.text.delta`) e il suo contenuto.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct WireEvent {
    pub kind: String,
    pub data: Value,
}

/// L'evento di un flusso SSE. Il contenuto e' il campo `data` (o `properties`)
/// dell'oggetto, o l'oggetto stesso se non ha ne' l'uno ne' l'altro; il tipo
/// e' il campo `type` o, in mancanza, il nome dell'evento SSE. Un corpo che non
/// e' un oggetto JSON o senza tipo non e' un evento.
pub(super) fn parse_event(sse: &SseEvent) -> Option<WireEvent> {
    let value: Value = serde_json::from_str(&sse.data).ok()?;
    let object = value.as_object()?;
    let kind = object.get("type").and_then(Value::as_str).or(sse.name.as_deref()).filter(|k| !k.is_empty())?;
    let data = ["data", "properties"]
        .iter()
        .find_map(|key| object.get(*key).filter(|v| v.is_object()))
        .cloned()
        .unwrap_or_else(|| value.clone());
    Some(WireEvent { kind: kind.to_string(), data })
}

/// Il primo valore non vuoto fra `keys`, come testo (un numero diventa testo).
pub(super) fn str_of(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| match value.get(*key)? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    })
}

/// Il primo valore presente fra `keys`.
pub(super) fn value_of<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|key| value.get(*key).filter(|v| !v.is_null()))
}

/// La sessione a cui appartiene un evento.
pub(super) fn session_of(data: &Value) -> Option<String> {
    str_of(data, &["sessionID", "sessionId", "session_id"])
        .or_else(|| data.get("session").and_then(|session| str_of(session, &["id"])))
}

/// Un testo dentro un valore: una stringa, o un oggetto con `text`/`content`,
/// o un elenco di parti con testo (unite da a capo).
pub(super) fn text_of(value: &Value) -> Option<String> {
    let text = match value {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts.iter().filter_map(text_of).collect::<Vec<_>>().join("\n"),
        Value::Object(_) => ["text", "content", "message", "prompt"].iter().find_map(|k| text_of(value.get(*k)?))?,
        _ => return None,
    };
    (!text.trim().is_empty()).then_some(text)
}

/// Un elenco di testi (`resources`, `choices`): le stringhe, o il testo/titolo
/// degli oggetti.
pub(super) fn strings_of(value: Option<&Value>) -> Vec<String> {
    let Some(Value::Array(list)) = value else { return Vec::new() };
    list.iter()
        .filter_map(|entry| match entry {
            Value::String(s) if !s.is_empty() => Some(s.clone()),
            Value::Object(_) => str_of(entry, &["label", "title", "name", "text", "value"]),
            _ => None,
        })
        .collect()
}

/// L'id e' sicuro da mettere in un percorso HTTP.
pub(super) fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}
