//! Gli strumenti di Pi come elementi della chat: titolo e input dagli
//! argomenti, diff dagli argomenti di `edit`/`write` o dal diff unificato che
//! `edit` mette nei dettagli del risultato. Tollerante: ogni forma e' accettata.

use crate::chat::{cut, FileDiff};
use serde_json::Value;

/// Byte dell'input di uno strumento.
const INPUT_MAX_BYTES: usize = 16 * 1024;
/// Byte del diff di un file.
const DIFF_MAX_BYTES: usize = 96 * 1024;
/// Caratteri del titolo.
const TITLE_MAX_CHARS: usize = 200;
/// Chiavi degli argomenti che riassumono la chiamata, in ordine di preferenza.
const TITLE_KEYS: [&str; 7] = ["command", "path", "file_path", "pattern", "url", "query", "description"];
/// Strumenti di Pi che modificano un file.
const EDIT_TOOL: &str = "edit";
const WRITE_TOOL: &str = "write";

/// Riassunto di una riga della chiamata (comando, file, pattern...).
pub(super) fn title(args: &Value) -> Option<String> {
    let raw = TITLE_KEYS.iter().find_map(|key| args.get(*key).and_then(Value::as_str))?;
    let one_line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let title: String = one_line.chars().take(TITLE_MAX_CHARS).collect();
    (!title.is_empty()).then_some(title)
}

/// Gli argomenti come JSON leggibile, limitato.
pub(super) fn input_text(args: &Value) -> String {
    let mut text = match args {
        Value::Null => String::new(),
        other => serde_json::to_string_pretty(other).unwrap_or_default(),
    };
    cut(&mut text, INPUT_MAX_BYTES);
    text
}

fn path_of(args: &Value) -> Option<&str> {
    ["path", "file_path"].iter().find_map(|key| args.get(*key)?.as_str()).filter(|path| !path.is_empty())
}

fn str_field<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str()
}

/// Le righe di `text`, ognuna con `sign` davanti e a capo.
fn signed_lines(out: &mut String, text: &str, sign: char) {
    for line in text.lines() {
        out.push(sign);
        out.push_str(line);
        out.push('\n');
    }
}

/// Testo vecchio e nuovo di una sostituzione.
fn pair(value: &Value) -> Option<(&str, &str)> {
    Some((str_field(value, "oldText")?, str_field(value, "newText")?))
}

/// Le sostituzioni di `edit` (`edits: [{oldText, newText}]`, o una sola ai primi livelli).
fn replacements(args: &Value) -> Vec<(&str, &str)> {
    match args.get("edits").and_then(Value::as_array) {
        Some(edits) => edits.iter().filter_map(pair).collect(),
        None => pair(args).into_iter().collect(),
    }
}

fn finish(path: &str, mut patch: String) -> FileDiff {
    patch.truncate(patch.trim_end_matches('\n').len());
    let truncated = cut(&mut patch, DIFF_MAX_BYTES);
    FileDiff { path: path.to_string(), patch, truncated }
}

/// Il diff che gli argomenti di `edit` o `write` descrivono, se c'e'.
pub(super) fn diff_from_args(tool: &str, args: &Value) -> Option<FileDiff> {
    let path = path_of(args)?;
    let mut patch = String::new();
    match tool {
        EDIT_TOOL => {
            let edits = replacements(args);
            if edits.is_empty() {
                return None;
            }
            for (old, new) in edits {
                patch.push_str(&format!("@@ -{} +{} @@\n", old.lines().count(), new.lines().count()));
                signed_lines(&mut patch, old, '-');
                signed_lines(&mut patch, new, '+');
            }
        }
        WRITE_TOOL => {
            let content = str_field(args, "content")?;
            patch.push_str(&format!("@@ -0,0 +1,{} @@\n", content.lines().count()));
            signed_lines(&mut patch, content, '+');
        }
        _ => return None,
    }
    Some(finish(path, patch))
}

/// Il file degli argomenti di uno strumento, se c'e'.
pub(super) fn file_of(args: &Value) -> Option<String> {
    path_of(args).map(str::to_string)
}

/// Il diff unificato dei dettagli del risultato, senza le intestazioni dei
/// file (`---`/`+++`): il path e' a parte. Senza `path` (dagli argomenti) si
/// usa quello dell'intestazione.
pub(super) fn diff_from_patch(path: Option<&str>, patch: &str) -> Option<FileDiff> {
    let header_path = patch
        .lines()
        .find_map(|line| line.strip_prefix("+++ "))
        .map(|path| path.trim().trim_start_matches("b/").to_string());
    let path = path.map(str::to_string).or(header_path).filter(|path| !path.is_empty())?;
    let (at, _) = patch.match_indices("@@").find(|(at, _)| *at == 0 || patch.as_bytes()[at - 1] == b'\n')?;
    Some(finish(&path, patch[at..].to_string()))
}
