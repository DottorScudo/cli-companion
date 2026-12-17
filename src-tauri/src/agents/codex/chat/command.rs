//! La riga di avvio del TUI riscritta perche' si colleghi al server del tab.
//! Logica pura. La riga salvata nella sessione e quella digitata dall'utente
//! restano `codex --no-daemon --profile cli-companion ...`: la porta del
//! server cambia a ogni avvio, quindi `--remote` si inserisce solo all'ultimo
//! momento, qui. Il token non e' mai nella riga: il TUI lo legge dalla
//! variabile d'ambiente che `--remote-auth-token-env` indica.

use super::wire::is_safe_id;

/// I token della riga, separati da spazi e con le virgolette doppie rispettate
/// (`"Load and follow the x skill."` e' un token solo). Sono porzioni della
/// riga originale.
fn tokens(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut quoted = false;
    for (at, c) in line.char_indices() {
        if c == '"' {
            quoted = !quoted;
            start.get_or_insert(at);
        } else if c.is_whitespace() && !quoted {
            if let Some(from) = start.take() {
                out.push(&line[from..at]);
            }
        } else {
            start.get_or_insert(at);
        }
    }
    if let Some(from) = start {
        out.push(&line[from..]);
    }
    out
}

/// Il programma e' `codex` (anche con un percorso o un'estensione).
fn is_program(token: &str, names: &[&str]) -> bool {
    let name = token.trim_matches('"').rsplit(['/', '\\']).next().unwrap_or_default().to_ascii_lowercase();
    names.contains(&name.as_str())
}

/// Il sottocomando di ripresa.
const RESUME: &str = "resume";

/// La riga sceglie gia' un server: non si tocca.
fn has_remote(tokens: &[&str]) -> bool {
    tokens.iter().any(|token| {
        matches!(*token, "--remote" | "--remote-auth-token-env")
            || token.starts_with("--remote=")
            || token.starts_with("--remote-auth-token-env=")
    })
}

/// L'id della sessione di una ripresa (`codex ... resume <id>`), se c'e' ed e' sicuro.
pub(super) fn requested_thread(line: &str) -> Option<String> {
    let tokens = tokens(line);
    let at = tokens.iter().skip(1).position(|token| *token == RESUME)? + 1;
    let id = tokens.get(at + 1)?.trim_matches('"');
    (!id.starts_with('-') && is_safe_id(id)).then(|| id.to_string())
}

/// `codex --remote <url> --remote-auth-token-env <var> <resto>`: toglie
/// `--no-daemon` (con `--remote` non c'e' daemon da evitare) e tiene il resto
/// (`--profile`, `--model`, `-c ...`, il prompt) com'e'. In una ripresa
/// (`codex ... resume <id>`) le opzioni del server vanno dopo l'id, come nella
/// forma `codex resume <id> --remote ...` che il TUI accetta. `None` se la riga
/// non lancia `codex` o sceglie gia' un server.
pub(super) fn rewrite(line: &str, names: &[&str], url: &str, token_env: &str) -> Option<String> {
    let tokens = tokens(line);
    let program = *tokens.first()?;
    if !is_program(program, names) || has_remote(&tokens) {
        return None;
    }
    let kept: Vec<&str> = tokens[1..].iter().copied().filter(|token| *token != "--no-daemon").collect();
    let remote = ["--remote", url, "--remote-auth-token-env", token_env];
    let mut out = vec![program];
    match kept.iter().position(|token| *token == RESUME) {
        Some(at) => {
            // Il sottocomando e il suo id (se c'e': la ripresa dell'ultima non ne ha).
            let mut end = at + 1;
            if kept.get(end).is_some_and(|token| !token.starts_with('-')) {
                end += 1;
            }
            out.extend(&kept[..end]);
            out.extend(remote);
            out.extend(&kept[end..]);
        }
        None => {
            out.extend(remote);
            out.extend(kept);
        }
    }
    Some(out.join(" "))
}
