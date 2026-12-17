//! Come uno strumento di OpenCode diventa un elemento della chat: titolo,
//! testo dell'input e dell'output, diff e stato. Usato dagli eventi in diretta
//! (`mapping`) e dalla storia (`history`), cosi' lo stesso strumento ha lo
//! stesso aspetto in entrambi.

use super::diff::{edit_diff, write_diff};
use super::wire::{str_of, text_of, value_of};
use crate::chat::{FileDiff, ToolStatus};
use serde_json::Value;

/// Caratteri del titolo di uno strumento.
const TITLE_CHARS: usize = 120;

/// Il testo dell'input: una stringa com'e', altrimenti il JSON.
pub(super) fn input_text(input: &Value) -> String {
    match input {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Un titolo breve per lo strumento: il primo argomento che lo descrive.
pub(super) fn title_for(input: &Value) -> Option<String> {
    let title = str_of(input, &["description", "command", "filePath", "path", "pattern", "url", "query"])?;
    let first_line = title.lines().next().unwrap_or_default().trim();
    (!first_line.is_empty()).then(|| first_line.chars().take(TITLE_CHARS).collect())
}

/// L'output di uno strumento: un testo, o il JSON di cio' che ha restituito.
pub(super) fn output_text(payload: &Value) -> Option<String> {
    let value = value_of(payload, &["output", "result", "text", "content"])?;
    text_of(value).or_else(|| (!value.is_string()).then(|| value.to_string()))
}

/// Il messaggio di errore di uno strumento fallito.
pub(super) fn error_text(payload: &Value) -> Option<String> {
    let error = value_of(payload, &["error", "message"])?;
    text_of(error).or_else(|| Some(error.to_string()))
}

/// Uno stato scritto dal server (`completed`, `error`...) come stato dell'elemento.
pub(super) fn status_of(word: &str) -> ToolStatus {
    match word.to_ascii_lowercase().as_str() {
        "completed" | "complete" | "success" | "succeeded" | "done" | "ok" => ToolStatus::Done,
        "error" | "failed" | "failure" => ToolStatus::Error,
        "pending" | "queued" => ToolStatus::Pending,
        _ => ToolStatus::Running,
    }
}

/// Le modifiche ai file di uno strumento: un diff gia' fatto dal server
/// (`diff`/`patch` come testo) oppure, per `write` e `edit`, quello calcolato
/// dagli argomenti.
pub(super) fn diffs_for(name: &str, input: &Value, payload: &Value) -> Vec<FileDiff> {
    let path = str_of(input, &["filePath", "path", "file"]).unwrap_or_default();
    let ready = value_of(payload, &["diff", "patch"]).and_then(Value::as_str).filter(|d| !d.trim().is_empty());
    if let Some(patch) = ready {
        return vec![FileDiff { path, patch: patch.to_string(), truncated: false }];
    }
    if path.is_empty() {
        return Vec::new();
    }
    match name.to_ascii_lowercase().as_str() {
        "write" => str_of(input, &["content"]).map(|content| write_diff(&path, &content)).into_iter().collect(),
        "edit" => {
            let old = str_of(input, &["oldString", "old_string", "oldText"]);
            let new = str_of(input, &["newString", "new_string", "newText"]);
            match (old, new) {
                (Some(old), Some(new)) => vec![edit_diff(&path, &old, &new)],
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}
