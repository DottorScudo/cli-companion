//! La riga di avvio del TUI riscritta perche' si colleghi al server del tab.
//! Logica pura. La riga salvata nella sessione e quella digitata dall'utente
//! restano `opencode --standalone ...`: l'indirizzo del server cambia a ogni
//! avvio, quindi si inserisce solo all'ultimo momento, qui.

use super::wire::is_safe_id;

/// I token della riga, separati da spazi e con le virgolette doppie rispettate
/// (`--prompt "a b"` e' un token solo). Sono porzioni della riga originale.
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

/// Il programma e' `opencode` (anche con un percorso o un'estensione).
fn is_program(token: &str, names: &[&str]) -> bool {
    let name = token.trim_matches('"').rsplit(['/', '\\']).next().unwrap_or_default().to_ascii_lowercase();
    names.contains(&name.as_str())
}

/// Il valore di `--session`/`-s` della riga, se c'e' ed e' un id sicuro.
pub(super) fn requested_session(line: &str) -> Option<String> {
    let tokens = tokens(line);
    let mut at = 1;
    while at < tokens.len() {
        let token = tokens[at];
        let value = match token {
            "--session" | "-s" => tokens.get(at + 1).copied(),
            _ => token.strip_prefix("--session="),
        };
        if let Some(value) = value {
            let value = value.trim_matches('"');
            return is_safe_id(value).then(|| value.to_string());
        }
        at += 1;
    }
    None
}

/// Le opzioni che scelgono la sessione in un modo che la chat non sa seguire:
/// `--continue` riprende "l'ultima" e `--fork` ne copia una. Cambiarle in
/// `--session <id>` ne altererebbe il senso, quindi con queste la riga non si riscrive.
const SESSION_MODES: [&str; 3] = ["--continue", "-c", "--fork"];

/// La prima opzione della riga (che lancia `opencode`) che la chat non sa
/// seguire (`SESSION_MODES`); `None` se non ce n'e' o la riga non e' di `opencode`.
pub(super) fn incompatible_option(line: &str, names: &[&str]) -> Option<&'static str> {
    let tokens = tokens(line);
    if !is_program(tokens.first()?, names) {
        return None;
    }
    let mut at = 1;
    while at < tokens.len() {
        let token = tokens[at];
        at += 1;
        if matches!(token, "--session" | "-s") {
            // Il valore di `--session` non e' un'opzione.
            at += 1;
        } else if let Some(option) = SESSION_MODES.iter().copied().find(|option| *option == token) {
            return Some(option);
        }
    }
    None
}

/// `opencode --server <url> --session <id> <resto>`: toglie `--standalone` (il
/// server e' gia' stato avviato dall'app) e `--session` (la sessione e' quella
/// data); il resto (come `--prompt "..."`) resta com'e'. `None` se la riga non
/// lancia `opencode`, sceglie gia' un server o usa `--continue`/`--fork`
/// (`incompatible_option`): in questi casi la riga resta invariata.
pub(super) fn rewrite(line: &str, names: &[&str], url: &str, session: &str) -> Option<String> {
    let tokens = tokens(line);
    let program = *tokens.first()?;
    if !is_program(program, names) {
        return None;
    }
    let mut kept = Vec::new();
    let mut at = 1;
    while at < tokens.len() {
        let token = tokens[at];
        at += 1;
        match token {
            "--standalone" => {}
            _ if SESSION_MODES.contains(&token) => return None,
            "--session" | "-s" => at += 1,
            _ if token.starts_with("--session=") => {}
            _ if token == "--server" || token.starts_with("--server=") => return None,
            _ => kept.push(token),
        }
    }
    let mut out = vec![program, "--server", url, "--session", session];
    out.extend(kept);
    Some(out.join(" "))
}
