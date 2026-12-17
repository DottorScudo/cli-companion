//! Il ciclo di vita del server di un tab, dal lato del contratto `ChatBridge`:
//!
//! 1. `prepare` (all'apertura del terminale) avvia il lancio di `codex
//!    app-server` con l'ambiente del terminale e mette il suo token
//!    nell'ambiente della shell;
//! 2. `command` (prima di scrivere la riga di avvio nella shell) attende il
//!    server e riscrive la riga perche' il TUI si colleghi con `--remote`;
//! 3. `open_server` (all'apertura della chat) restituisce lo stesso server;
//! 4. `release` (alla fine del terminale) ferma il server.
//!
//! Se qualcosa non va (versione di Codex non provata, server che non parte), il
//! terminale parte comunque con la riga originale (`--no-daemon`, senza chat)
//! e la chat riporta il motivo.

use super::command::{requested_thread, rewrite};
use super::server::{self, Slot, TabServer, TOKEN_ENV};
use crate::agents::{LaunchContext, SessionResume};
use crate::platform::Target;
use std::sync::Arc;
use std::time::Duration;

/// Attesa massima che il server sia pronto: Codex parte e, la prima volta, la
/// sonda degli hook costa un secondo in piu'.
const READY_TIMEOUT: Duration = Duration::from_secs(40);

const IN_WSL: &str = "La chat di Codex non e' ancora disponibile in WSL: usa il terminale";
const NOT_LAUNCHED: &str =
    "Questo terminale non e' stato avviato con il server della chat: apri Codex dal menu di avvio dell'app";

/// Avvia il lancio del server del tab e restituisce le variabili da mettere
/// nell'ambiente della shell. In WSL non c'e' chat (il server non sarebbe
/// raggiungibile): il motivo resta per l'apertura della chat e il terminale
/// parte come sempre.
pub(super) fn prepare(ctx: &LaunchContext) -> Result<Vec<(String, String)>, String> {
    if ctx.target != Target::Windows {
        server::fail(&ctx.tab_id, IN_WSL);
        return Ok(Vec::new());
    }
    match TabServer::start(ctx) {
        Ok((server, token)) => {
            server::register(&ctx.tab_id, Slot::Ready(server));
            Ok(vec![(TOKEN_ENV.to_string(), token)])
        }
        Err(e) => {
            server::fail(&ctx.tab_id, &e);
            Err(e)
        }
    }
}

/// Il server e' utilizzabile (versione supportata e in ascolto); altrimenti si
/// ferma e il motivo resta al tab.
fn ensure_usable(tab_id: &str, server: &TabServer) -> Result<(), String> {
    let usable = server.wait_ready(READY_TIMEOUT);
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
    let names = super::super::Codex.resume_spec().command_names;
    let Some(rewritten) = rewrite(line, &names, &server.url(), TOKEN_ENV) else { return Ok(line.to_string()) };
    server.set_requested_thread(requested_thread(line));
    Ok(rewritten)
}

/// Il server del tab per la chat. Se il server non e' utilizzabile, l'errore
/// dice perche': la chat non si apre e il terminale funziona senza.
pub(super) fn open_server(tab_id: &str) -> Result<Arc<TabServer>, String> {
    let server = match server::slot_of(tab_id) {
        None => return Err(NOT_LAUNCHED.to_string()),
        Some(Slot::Failed(reason)) => return Err(reason),
        Some(Slot::Ready(server)) => server,
    };
    ensure_usable(tab_id, &server)?;
    Ok(server)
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
    /// con un nome non ammesso: il token deve poter arrivare alla shell.
    #[test]
    fn the_variable_names_prepare_launch_returns_are_valid_for_the_shell() {
        assert!(is_valid_env_name(TOKEN_ENV), "{TOKEN_ENV}");
    }

    #[test]
    fn a_tab_that_was_never_prepared_keeps_its_line() {
        let line = "codex --no-daemon --profile cli-companion";
        assert_eq!(command("launch-never-prepared", line), Ok(line.to_string()));
        assert!(open_server("launch-never-prepared").is_err_and(|e| e == NOT_LAUNCHED));
        release("launch-never-prepared");
    }

    #[test]
    fn a_failed_tab_reports_why_and_cannot_be_opened() {
        server::fail("launch-failed", "il server si e' fermato");
        assert_eq!(command("launch-failed", "codex"), Err("il server si e' fermato".to_string()));
        assert!(open_server("launch-failed").is_err_and(|e| e == "il server si e' fermato"));
        release("launch-failed");
        assert!(open_server("launch-failed").is_err_and(|e| e == NOT_LAUNCHED));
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

    #[test]
    fn a_ready_tab_gets_the_line_rewritten_and_remembers_the_resumed_thread() {
        use super::super::tests::fake_server::FakeCodex;
        let fake = FakeCodex::start("secret", |_, _| {});
        let server = TabServer::external(fake.endpoint());
        server::register("launch-ready", Slot::Ready(Arc::clone(&server)));
        let line = "codex --no-daemon --profile cli-companion resume 019abc";
        let rewritten = command("launch-ready", line).expect("riga riscritta");
        assert_eq!(
            rewritten,
            format!(
                "codex --profile cli-companion resume 019abc --remote ws://127.0.0.1:{} \
                 --remote-auth-token-env {TOKEN_ENV}",
                fake.port
            )
        );
        assert_eq!(server.requested_thread().as_deref(), Some("019abc"));
        assert!(open_server("launch-ready").is_ok());
        // Una riga che non lancia Codex non si tocca.
        assert_eq!(command("launch-ready", "ls -la"), Ok("ls -la".to_string()));
        release("launch-ready");
        assert!(open_server("launch-ready").is_err());
    }
}
