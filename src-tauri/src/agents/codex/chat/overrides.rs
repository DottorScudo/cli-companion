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
//! valore e' scritto con stringhe letterali TOML (apici singoli) e contiene
//! almeno uno spazio, cosi' viene sempre messo fra virgolette; il percorso
//! dell'app non puo' avere i caratteri che `cmd` interpreta (`exe_is_safe`).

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

/// Il percorso dell'app puo' stare in un override: niente caratteri che `cmd`,
/// le virgolette o TOML interpreterebbero, ne' backslash (si usano gli slash).
pub(super) fn exe_is_safe(exe: &str) -> bool {
    !exe.is_empty()
        && !exe.chars().any(|c| {
            c.is_control() || matches!(c, '"' | '\'' | '`' | '$' | '%' | '!' | '&' | '|' | '<' | '>' | '^' | '\\')
        })
}

/// Il server MCP di cli-companion, come lo dichiara il profilo.
pub(super) fn mcp_override(exe: &str) -> String {
    let vars: Vec<String> = MCP_ENV_VARS.iter().map(|name| format!("'{name}'")).collect();
    format!(
        "mcp_servers.{SERVER} = {{ command = '{exe}', args = ['--mcp'], env_vars = [{}], required = true }}",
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
                "hooks.{event} = [{{ hooks = [{{ type = 'command', command = '{line}', \
                 commandWindows = 'cmd.exe /d /c call {line}' }}] }}]"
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
    if !exe_is_safe(exe) {
        return Err("Il percorso dell'app non e' adatto agli hook di Codex".to_string());
    }
    let mut all = vec![mcp_override(exe)];
    all.extend(hook_overrides(exe));
    Ok(all)
}
