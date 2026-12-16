//! Cio' che il server del tab riceve con `-c` (override della configurazione).
//!
//! In modalita' `--remote` il TUI non porta al server il server MCP e gli hook
//! del profilo `cli-companion` (provato, `docs/analisi/codex-chat.md`, E12):
//! `app-server` non accetta `--profile`, quindi li si dà al server con `-c`,
//! uguali a quelli del profilo (`package.rs`). Gli hook di un livello `-c`
//! partono solo se "fidati": `hooks.state` porta l'impronta (`currentHash`)
//! che il server stesso calcola (`trust.rs`).
//!
//! `-c` e' etichettato "Deprecated" nell'help di Codex: se un giorno il
//! server non parte con questi override, la chat non si apre e il tab parte
//! con la riga originale.
//!
//! Il comando di Codex su Windows passa da `cmd /c` (gli shim npm): ogni
//! valore e' una stringa letterale TOML (apici singoli, o tripli se il
//! percorso ha un apostrofo) e contiene almeno uno spazio, cosi' viene sempre
//! messo fra virgolette. Nel valore degli hook il percorso e' a sua volta fra
//! virgolette, che `cmd` (e lo shim, con `%*`) legge come interruzioni di
//! quotatura: lì i caratteri `& | < > ^ %` non si possono passare in modo
//! affidabile, e il percorso che li contiene e' rifiutato dicendo quale (`exe_problem`).

use super::super::package::{HOOKS, SERVER};
use super::super::ID;
use serde_json::Value;

/// Variabili d'ambiente che il server MCP riceve dal processo di Codex
/// (le stesse di `profile` in `package.rs`).
const MCP_ENV_VARS: [&str; 3] = ["CLI_COMPANION_SESSION", "CLI_COMPANION_TOKEN", "CLI_COMPANION_PORT"];

/// Un hook fidato: la chiave con cui il server lo elenca e la sua impronta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HookTrust {
    pub key: String,
    pub hash: String,
}

/// Perche' il percorso dell'app non puo' stare in un override, con il carattere
/// e il percorso nel messaggio; `None` se va bene. L'apostrofo si codifica
/// (`toml_literal`); restano fuori i caratteri che la shell di Codex (`$`,
/// backtick, `%`, `!`: gli stessi del profilo, `is_shell_safe_path`) o `cmd` su
/// Windows (`& | < > ^`) leggerebbero, le virgolette e il backslash (si usano gli slash).
pub(super) fn exe_problem(exe: &str) -> Option<String> {
    if exe.is_empty() {
        return Some("Il percorso dell'app e' vuoto".to_string());
    }
    let unsafe_char = |c: char| {
        c.is_control()
            || matches!(c, '"' | '$' | '`' | '%' | '!' | '\\')
            || (cfg!(windows) && matches!(c, '&' | '|' | '<' | '>' | '^'))
    };
    if let Some(found) = exe.chars().find(|c| unsafe_char(*c)) {
        let which = if found.is_control() {
            "un carattere di controllo".to_string()
        } else {
            format!("il carattere «{found}»")
        };
        return Some(format!(
            "Il percorso dell'app contiene {which}, che non si puo' passare in sicurezza agli hook di Codex: {exe}"
        ));
    }
    if exe.contains("'''") || exe.ends_with('\'') {
        return Some(format!(
            "Il percorso dell'app ha una sequenza di apostrofi che non si puo' codificare per Codex: {exe}"
        ));
    }
    None
}

/// Il testo come stringa letterale TOML: fra apici singoli, o tripli se contiene
/// un apostrofo (il chiamante ha gia' escluso tre apostrofi di fila e uno finale).
fn toml_literal(text: &str) -> String {
    if text.contains('\'') {
        format!("'''{text}'''")
    } else {
        format!("'{text}'")
    }
}

/// Il server MCP di cli-companion, come lo dichiara il profilo.
pub(super) fn mcp_override(exe: &str) -> String {
    let vars: Vec<String> = MCP_ENV_VARS.iter().map(|name| format!("'{name}'")).collect();
    format!(
        "mcp_servers.{SERVER} = {{ command = {}, args = ['--mcp'], env_vars = [{}], required = true }}",
        toml_literal(exe),
        vars.join(", ")
    )
}

/// Gli hook di cli-companion, uno per evento, come li dichiara il profilo:
/// la riga di comando e la sua forma per Windows (che passa da `cmd`).
pub(super) fn hook_overrides(exe: &str) -> Vec<String> {
    HOOKS
        .iter()
        .map(|(event, kind)| {
            let line = format!(r#""{exe}" --notify {kind} {ID}"#);
            format!(
                "hooks.{event} = [{{ hooks = [{{ type = 'command', command = {}, commandWindows = {} }}] }}]",
                toml_literal(&line),
                toml_literal(&format!("cmd.exe /d /c call {line}"))
            )
        })
        .collect()
}

/// L'approvazione degli hook: `hooks.state` con l'impronta di ciascuno. `None`
/// se non c'e' nulla da fidarsi o un valore non e' sicuro come stringa TOML.
pub(super) fn trust_override(trusted: &[HookTrust]) -> Option<String> {
    let plain = |text: &str| !text.contains('\'') && !text.chars().any(char::is_control);
    if trusted.is_empty() || !trusted.iter().all(|hook| plain(&hook.key) && plain(&hook.hash)) {
        return None;
    }
    let entries: Vec<String> =
        trusted.iter().map(|hook| format!("'{}' = {{ trusted_hash = '{}' }}", hook.key, hook.hash)).collect();
    Some(format!("hooks.state = {{ {} }}", entries.join(", ")))
}

/// Gli hook di sessione (`-c`) che il server elenca con `hooks/list`, con la
/// loro impronta. Un hook senza chiave o impronta non conta.
pub(super) fn parse_hooks_list(reply: &Value) -> Vec<HookTrust> {
    let entries = reply.get("data").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    entries
        .iter()
        .filter_map(|entry| entry.get("hooks").and_then(Value::as_array))
        .flatten()
        .filter(|hook| hook.get("source").and_then(Value::as_str) == Some("sessionFlags"))
        .filter_map(|hook| {
            let key = hook.get("key").and_then(Value::as_str)?;
            let hash = hook.get("currentHash").and_then(Value::as_str)?;
            Some(HookTrust { key: key.to_string(), hash: hash.to_string() })
        })
        .collect()
}

/// Gli override senza l'approvazione degli hook: servono alla sonda che la ricava.
pub(super) fn base_overrides(exe: &str) -> Result<Vec<String>, String> {
    if let Some(problem) = exe_problem(exe) {
        return Err(problem);
    }
    let mut all = vec![mcp_override(exe)];
    all.extend(hook_overrides(exe));
    Ok(all)
}
