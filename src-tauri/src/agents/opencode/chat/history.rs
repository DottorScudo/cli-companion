//! La storia di una sessione: la risposta di `GET /api/session/{id}/message`
//! come elementi della chat. Lettura tollerante (vedi `wire`): un messaggio o
//! una parte che non si capisce si salta, mai un errore.

use super::tools::{diffs_for, error_text, input_text, output_text, status_of, title_for};
use super::wire::{str_of, text_of, value_of};
use crate::chat::{ChatItem, ChatOrigin, ToolStatus};
use serde_json::Value;

/// Gli elementi della storia, dal piu' vecchio al piu' recente.
pub(super) fn items_from_messages(body: &Value) -> Vec<ChatItem> {
    let mut messages = message_list(body);
    // Il server elenca dal piu' recente; se i messaggi portano un istante lo si verifica.
    if newest_first(&messages) {
        messages.reverse();
    }
    messages.iter().enumerate().flat_map(|(at, message)| items_of(message, at)).collect()
}

/// L'elenco dei messaggi: la risposta stessa, o il primo elenco che contiene.
fn message_list(body: &Value) -> Vec<&Value> {
    let list = match body {
        Value::Array(list) => Some(list),
        _ => ["items", "messages", "data"].iter().find_map(|key| body.get(*key)?.as_array()),
    };
    list.map(|list| list.iter().filter(|m| m.is_object()).collect()).unwrap_or_default()
}

/// L'istante di creazione di un messaggio, se c'e'.
fn created_at(message: &Value) -> Option<f64> {
    let time = value_of(message, &["time", "createdAt", "created", "timestamp"])?;
    time.as_f64().or_else(|| value_of(time, &["created", "start"])?.as_f64())
}

/// Il primo messaggio e' piu' recente dell'ultimo. Senza istanti vale quanto dice il server: dal piu' recente.
fn newest_first(messages: &[&Value]) -> bool {
    match (messages.first().and_then(|m| created_at(m)), messages.last().and_then(|m| created_at(m))) {
        (Some(first), Some(last)) => first > last,
        _ => true,
    }
}

fn items_of(message: &Value, at: usize) -> Vec<ChatItem> {
    let key = str_of(message, &["id", "messageID"]).unwrap_or_else(|| format!("m{at}"));
    let role = str_of(message, &["role", "type", "kind"]).unwrap_or_default().to_ascii_lowercase();
    if role.contains("user") {
        let text = value_of(message, &["text", "content", "parts", "prompt"]).and_then(text_of);
        return text
            .map(|text| ChatItem::User { id: format!("user:{key}"), text, origin: ChatOrigin::Chat, truncated: false })
            .into_iter()
            .collect();
    }
    if !role.contains("assistant") {
        return Vec::new();
    }
    match value_of(message, &["content", "parts", "items"]) {
        Some(Value::Array(parts)) => {
            parts.iter().enumerate().filter_map(|(index, part)| part_item(part, &format!("{key}:{index}"))).collect()
        }
        Some(Value::String(text)) if !text.trim().is_empty() => {
            vec![ChatItem::Assistant {
                id: format!("text:{key}"),
                text: text.clone(),
                streaming: false,
                truncated: false,
            }]
        }
        _ => Vec::new(),
    }
}

/// Una parte di un messaggio dell'assistente.
fn part_item(part: &Value, fallback_key: &str) -> Option<ChatItem> {
    let key = str_of(part, &["id", "partID", "callID"]).unwrap_or_else(|| fallback_key.to_string());
    match str_of(part, &["type", "kind"])?.to_ascii_lowercase().as_str() {
        "text" => {
            let text = value_of(part, &["text", "content"]).and_then(text_of)?;
            Some(ChatItem::Assistant { id: format!("text:{key}"), text, streaming: false, truncated: false })
        }
        "reasoning" | "thinking" => {
            let text = value_of(part, &["text", "content"]).and_then(text_of)?;
            Some(ChatItem::Reasoning { id: format!("reasoning:{key}"), text, streaming: false, truncated: false })
        }
        "tool" | "tool-call" | "tool_use" | "tool-invocation" => Some(tool_item(part, &key)),
        _ => None,
    }
}

fn tool_item(part: &Value, key: &str) -> ChatItem {
    // Lo stato di uno strumento puo' stare nella parte o in un oggetto `state`.
    let state = value_of(part, &["state"]).filter(|s| s.is_object()).unwrap_or(part);
    let name = str_of(part, &["name", "tool", "toolName"]).unwrap_or_else(|| "tool".to_string());
    let input = value_of(state, &["input", "args", "arguments"]).or_else(|| value_of(part, &["input"]));
    let input = input.cloned().unwrap_or(Value::Null);
    let status = str_of(state, &["status"]).map_or(ToolStatus::Done, |word| status_of(&word));
    let (output, diffs) = match status {
        ToolStatus::Done => (output_text(state), diffs_for(&name, &input, state)),
        ToolStatus::Error => (error_text(state).or_else(|| output_text(state)), Vec::new()),
        _ => (None, Vec::new()),
    };
    ChatItem::Tool {
        id: format!("tool:{key}"),
        title: title_for(&input),
        input: input_text(&input),
        name,
        status,
        output,
        diffs,
        truncated: false,
    }
}
