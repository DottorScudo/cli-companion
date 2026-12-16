//! Il ciclo di vita del server di un tab, dal lato del contratto `ChatBridge`:
//!
//! 1. `prepare` (all'apertura del terminale) avvia `opencode serve` con
//!    l'ambiente del terminale e mette la sua password nell'ambiente della shell;
//! 2. `command` (prima di scrivere la riga di avvio nella shell) attende il
//!    server, sceglie la sessione (quella della ripresa o una nuova) e riscrive
//!    la riga perche' il TUI si colleghi con `--server ... --session ...`;
//! 3. `open_server` (all'apertura della chat) restituisce lo stesso server e la
//!    stessa sessione;
//! 4. `release` (alla fine del terminale) ferma il server.
//!
//! Se qualcosa non va, il terminale parte comunque con la riga originale
//! (`--standalone`, senza chat) e la chat riporta il motivo.

use super::command::{requested_session, rewrite};
use super::server::{self, Slot, TabServer, PASSWORD_ENV};
use super::wire::is_safe_id;
use crate::agents::{AgentIntegration, LaunchContext, SessionResume};
use crate::platform::Target;
use crate::ttl_cache::TtlCache;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// Attesa massima che il server risponda dopo l'avvio.
const READY_TIMEOUT: Duration = Duration::from_secs(25);
/// Per quanto si ricorda la versione rilevata (`opencode --version` e' lento).
const VERSION_TTL: Duration = Duration::from_secs(60);
/// Attesa massima, all'apertura della chat, della riga di avvio che sceglie la sessione.
const LAUNCH_WAIT: Duration = Duration::from_secs(30);

const IN_WSL: &str = "La chat di OpenCode non e' ancora disponibile in WSL: usa il terminale";
const NOT_LAUNCHED: &str =
    "Questo terminale non e' stato avviato con il server della chat: apri OpenCode dal menu di avvio dell'app";

/// Avvia il server del tab e restituisce le variabili da mettere nell'ambiente
/// della shell. In WSL non c'e' chat (il server non sarebbe raggiungibile): il
/// motivo resta per l'apertura della chat e il terminale parte come sempre.
pub(super) fn prepare(ctx: &LaunchContext) -> Result<Vec<(String, String)>, String> {
    if ctx.target != Target::Windows {
        server::fail(&ctx.tab_id, IN_WSL);
        return Ok(Vec::new());
    }
    match TabServer::start(ctx) {
        Ok((server, password)) => {
            server::register(&ctx.tab_id, Slot::Ready(server));
            Ok(vec![(PASSWORD_ENV.to_string(), password)])
        }
        Err(e) => {
            server::fail(&ctx.tab_id, &e);
            Err(e)
        }
    }
}

/// Se la versione di OpenCode e' quella supportata. `opencode --version`
/// costa un secondo: l'esito si ricorda per un minuto.
fn check_version() -> Result<(), String> {
    // Nei test il server e' finto: la versione installata sul PC non conta
    // (`version_error` ha i suoi test).
    if cfg!(test) {
        return Ok(());
    }
    static CACHE: OnceLock<TtlCache<(), Option<String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| TtlCache::new(VERSION_TTL));
    let version = cache.get(&()).unwrap_or_else(|| {
        let found = super::super::OpenCode.detect(&Target::Windows).version;
        cache.put((), found.clone());
        found
    });
    version_error(version.as_deref()).map_or(Ok(()), Err)
}

/// Il motivo per cui la versione non va bene; `None` se e' supportata.
fn version_error(version: Option<&str>) -> Option<String> {
    if super::super::version::is_supported(version) {
        return None;
    }
    Some(format!(
        "La chat funziona solo con OpenCode {}.x (versione trovata: {})",
        super::super::SUPPORTED_MAJOR,
        version.unwrap_or("sconosciuta")
    ))
}

/// Il server e' utilizzabile (versione supportata e in ascolto); altrimenti si
/// ferma e il motivo resta al tab.
fn ensure_usable(tab_id: &str, server: &TabServer) -> Result<(), String> {
    let usable = check_version().and_then(|()| server.wait_ready(READY_TIMEOUT));
    if let Err(reason) = &usable {
        server::fail(tab_id, reason);
    }
    usable
}

/// La riga di avvio per il tab. Un tab senza server torna com'e'; con un
/// server fallito e' un errore (il core lascia la riga com'e').
pub(super) fn command(tab_id: &str, line: &str) -> Result<String, String> {
    let server = match server::slot_of(tab_id) {
        None => return Ok(line.to_string()),
        Some(Slot::Failed(reason)) => return Err(reason),
        Some(Slot::Ready(server)) => server,
    };
    ensure_usable(tab_id, &server)?;
    let session =
        server.resolve_session(requested_session(line).as_deref()).inspect_err(|e| server::fail(tab_id, e))?;
    let names = super::super::OpenCode.resume_spec().command_names;
    Ok(rewrite(line, &names, &server.url(), &session).unwrap_or_else(|| line.to_string()))
}

/// Il server e la sessione del tab per la chat. La chat puo' aprirsi prima
/// che il terminale scriva la riga di avvio (e' la vista predefinita di un
/// tab): la sessione la sceglie la riga (una ripresa ne indica una), quindi la
/// si attende. Se la riga non arriva si crea una sessione nuova.
pub(super) fn open_server(tab_id: &str) -> Result<(Arc<TabServer>, String), String> {
    let server = match server::slot_of(tab_id) {
        None => return Err(NOT_LAUNCHED.to_string()),
        Some(Slot::Failed(reason)) => return Err(reason),
        Some(Slot::Ready(server)) => server,
    };
    ensure_usable(tab_id, &server)?;
    let chosen = server.wait_for_session(LAUNCH_WAIT);
    // Mentre si attendeva, la riga di avvio puo' aver trovato il server inutilizzabile.
    if let Some(Slot::Failed(reason)) = server::slot_of(tab_id) {
        return Err(reason);
    }
    let session = match chosen {
        Some(session) => session,
        None => server.resolve_session(None)?,
    };
    // L'id finisce in percorsi HTTP: un valore anomalo del server non passa.
    if !is_safe_id(&session) {
        return Err("Il server ha restituito una sessione non valida".to_string());
    }
    Ok((server, session))
}

/// Il terminale e' finito: ferma il server.
pub(super) fn release(tab_id: &str) {
    server::remove(tab_id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_supported_major_is_accepted() {
        assert_eq!(version_error(Some("2.4.0")), None);
        assert!(version_error(Some("1.14.3")).is_some_and(|m| m.contains("2.x") && m.contains("1.14.3")));
        assert!(version_error(None).is_some_and(|m| m.contains("sconosciuta")));
    }

    #[test]
    fn a_tab_that_was_never_prepared_keeps_its_line() {
        assert_eq!(command("launch-never-prepared", "opencode --standalone"), Ok("opencode --standalone".to_string()));
        release("launch-never-prepared");
    }

    #[test]
    fn a_failed_tab_reports_why_and_cannot_be_opened() {
        server::fail("launch-failed", "il server si e' fermato");
        assert_eq!(command("launch-failed", "opencode --standalone"), Err("il server si e' fermato".to_string()));
        assert!(open_server("launch-failed").is_err_and(|e| e == "il server si e' fermato"));
        release("launch-failed");
        assert!(open_server("launch-failed").is_err_and(|e| e == NOT_LAUNCHED));
    }

    #[test]
    fn the_chat_waits_for_the_session_the_launch_line_chooses() {
        use super::super::tests::fake_server::{FakeServer, Reply};
        let fake = FakeServer::start(|_| Reply::Json(200, r#"{"id":"ses_created_by_chat"}"#.to_string()));
        let server = TabServer::external(fake.endpoint("pw"));
        server::register("launch-waits", Slot::Ready(Arc::clone(&server)));
        let chooser = {
            let server = Arc::clone(&server);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(150));
                server.resolve_session(Some("ses_resumed")).unwrap();
            })
        };
        let (_, session) = open_server("launch-waits").unwrap();
        assert_eq!(session, "ses_resumed");
        chooser.join().unwrap();
        assert!(fake.requests_to("POST", "/api/session").is_empty(), "la chat non crea una sessione propria");
        release("launch-waits");
    }

    #[test]
    fn wsl_has_no_chat_and_starts_nothing() {
        let ctx = LaunchContext {
            tab_id: "launch-wsl".to_string(),
            target: Target::Wsl { distro: "Ubuntu".to_string() },
            dir: "/home/me".to_string(),
            env: Vec::new(),
        };
        assert_eq!(prepare(&ctx), Ok(Vec::new()));
        assert!(open_server("launch-wsl").is_err_and(|e| e == IN_WSL));
        release("launch-wsl");
    }
}
