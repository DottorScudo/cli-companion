//! Diff delle modifiche ai file, ricavati dagli argomenti degli strumenti:
//! il server non manda un diff nell'evento di un `write` o di un `edit`, ma
//! gli argomenti dicono cosa e' cambiato. Il formato e' un diff unificato con
//! un solo blocco (basta a mostrarlo).

use crate::chat::FileDiff;

/// Righe di `text` come le conta un diff (senza l'ultimo a capo).
fn lines_of(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    text.strip_suffix('\n').unwrap_or(text).split('\n').collect()
}

fn hunk(path: &str, from: &str, old: &[&str], new: &[&str]) -> FileDiff {
    let mut patch = format!("--- {from}\n+++ b/{path}\n@@ -{} +{} @@\n", range(old.len()), range(new.len()));
    for line in old {
        patch.push_str(&format!("-{line}\n"));
    }
    for line in new {
        patch.push_str(&format!("+{line}\n"));
    }
    FileDiff { path: path.to_string(), patch, truncated: false }
}

/// `1,3` per tre righe dalla prima; `0,0` per nessuna riga.
fn range(count: usize) -> String {
    if count == 0 {
        "0,0".to_string()
    } else {
        format!("1,{count}")
    }
}

/// La sostituzione di `old` con `new` in `path` (lo strumento `edit`).
pub(super) fn edit_diff(path: &str, old: &str, new: &str) -> FileDiff {
    hunk(path, &format!("a/{path}"), &lines_of(old), &lines_of(new))
}

/// Il file `path` scritto con `content` (lo strumento `write`): tutto aggiunto.
pub(super) fn write_diff(path: &str, content: &str) -> FileDiff {
    hunk(path, "/dev/null", &[], &lines_of(content))
}
