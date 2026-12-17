//! Il ciclo di vita del server di un tab, dal lato del contratto `ChatBridge`:
//!
//! 1. `prepare` (all'apertura del terminale) controlla la versione di OpenCode
//!    (una volta sola, prima di avviare qualcosa), avvia `opencode serve` con
//!    l'ambiente del terminale e mette la sua password nell'ambiente della shell;
//! 2. `command` (prima di scrivere la riga di avvio nella shell) attende il
//!    server, sceglie la sessione (quella della ripresa o una nuova) e riscrive
//!    la riga perche' il TUI si colleghi con `--server ... --session ...`;
//! 3. `open_server` (all'apertura della chat) restituisce lo stesso server e la
//!    stessa sessione. Non ferma mai il server: il TUI potrebbe usarlo, quindi
//!    un errore a questo punto rende solo la chat non disponibile;
//! 4. `release` (alla fine del terminale) ferma il server.
//!
//! Se qualcosa non va, il terminale parte comunque con la riga originale
//! (`--standalone`, senza chat) e la chat riporta il motivo.

use super::command::{incompatible_option, requested_session, rewrite};
use super::server::{self, Slot, TabServer, PASSWORD_ENV};
use super::wire::is_safe_id;
use crate::agents::{AgentIntegration, LaunchContext, SessionResume};
use crate::platform::Target;
use crate::ttl_cache::TtlCache;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// Attesa massima che il server risponda dopo l'avvio (nei test e' breve).
const READY_TIMEOUT: Duration = if cfg!(test) { Duration::from_millis(300) } else { Duration::from_secs(25) };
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
    // La versione si controlla qui, una volta, prima di avviare il server: una
    // versione non supportata non avvia nulla (il terminale parte standalone).
    if let Err(reason) = check_version() {
        server::fail(&ctx.tab_id, &reason);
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

/// La riga di avvio per il tab. Un tab senza server torna com'e'; con un
/// server fallito e' un errore (il core lascia la riga com'e').
pub(super) fn command(tab_id: &str, line: &str) -> Result<String, String> {
    let server = match server::slot_of(tab_id) {
        None => return Ok(line.to_string()),
        Some(Slot::Failed(reason)) => return Err(reason),
        Some(Slot::Ready(server)) => server,
    };
    let names = super::super::OpenCode.resume_spec().command_names;
    // `--continue`/`--fork` scelgono la sessione da soli: riscriverli ne cambierebbe
    // il senso, quindi il TUI parte com'e' e la chat dice perche' non c'e'.
    if let Some(option) = incompatible_option(line, &names) {
        let reason = format!("La chat non funziona con l'opzione {option} della riga di avvio: usa il terminale");
        server::fail(tab_id, &reason);
        return Err(reason);
    }
    // Qui il TUI non e' ancora collegato: un server che non risponde non serve a nessuno e si ferma.
    if let Err(reason) = server.wait_ready(READY_TIMEOUT) {
        server::fail(tab_id, &reason);
        return Err(reason);
    }
    let session =
        server.resolve_session(requested_session(line).as_deref()).inspect_err(|e| server::fail(tab_id, e))?;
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
    // Gia' pronto: nessun controllo. Se non risponde la chat non e' disponibile,
    // ma il server resta: potrebbe essere in uso dal TUI.
    server.wait_ready(READY_TIMEOUT)?;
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
    use crate::agents::is_valid_env_name;

    /// Il core scarta in silenzio (e fa partire il tab senza chat) le variabili
    /// con un nome non ammesso: la password deve poter arrivare alla shell.
    #[test]
    fn the_variable_names_prepare_launch_returns_are_valid_for_the_shell() {
        assert!(is_valid_env_name(PASSWORD_ENV), "{PASSWORD_ENV}");
    }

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
    fn a_late_failure_makes_the_chat_unavailable_without_stopping_the_server_the_tui_uses() {
        use super::super::tests::fake_server::{FakeServer, Reply};
        let fake = FakeServer::start(|_| Reply::Json(401, "{}".to_string()));
        let server = TabServer::external(fake.endpoint("pw"));
        server::register("launch-late", Slot::Ready(Arc::clone(&server)));
        assert!(open_server("launch-late").is_err_and(|e| e.contains("credenziali")));
        assert!(server.exit_reason().is_none(), "il server non si ferma");
        assert!(matches!(server::slot_of("launch-late"), Some(Slot::Ready(_))), "il tab resta con il suo server");
        release("launch-late");
        assert!(server.exit_reason().is_some());
    }

    #[test]
    fn an_already_ready_server_is_not_asked_again_when_the_chat_opens() {
        use super::super::tests::fake_server::{FakeServer, Reply};
        let fake = FakeServer::start(|_| Reply::Json(200, "{}".to_string()));
        let server = TabServer::external(fake.endpoint("pw"));
        server::register("launch-ready", Slot::Ready(Arc::clone(&server)));
        server.resolve_session(Some("ses_old")).unwrap();
        server.wait_ready(READY_TIMEOUT).unwrap();
        let asked = fake.requests().len();
        assert!(open_server("launch-ready").is_ok());
        assert_eq!(fake.requests().len(), asked);
        release("launch-ready");
    }

    #[test]
    fn a_line_with_continue_or_fork_stays_as_it_is_and_the_chat_says_why() {
        use super::super::tests::fake_server::{FakeServer, Reply};
        let fake = FakeServer::start(|_| Reply::Json(200, "{}".to_string()));
        let server = TabServer::external(fake.endpoint("pw"));
        server::register("launch-continue", Slot::Ready(server));
        let error = command("launch-continue", "opencode --standalone --continue").unwrap_err();
        assert!(error.contains("--continue"), "{error}");
        assert!(open_server("launch-continue").is_err_and(|e| e == error));
        release("launch-continue");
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
