//! Il lancio del terminale di un tab con la chat. Per gli agenti che leggono la
//! sessione da un processo di supporto (un server locale a cui si collega anche
//! l'agente nel terminale) la chat parte prima del terminale:
//!
//! 1. il frontend annuncia il lancio (`chat_stage_launch`, o `stage_launch` dal
//!    backend per i Bot) prima di aprire il terminale;
//! 2. `pty_spawn` chiede all'agente di prepararsi (`prepare_launch`): il
//!    processo parte con l'ambiente del terminale e le variabili che l'agente
//!    chiede finiscono nell'ambiente della shell;
//! 3. prima di scrivere la riga di avvio nella shell il frontend la fa
//!    riscrivere all'agente (`chat_launch_command`);
//! 4. alla fine del terminale (o all'uscita dell'app) l'agente ferma il processo.
//!
//! Il core non sa cosa l'agente avvii ne' cosa riscriva. Chi non ha bisogno di
//! nulla usa i comportamenti di base del contratto: nessuna variabile, riga invariata.

use super::hub::ChatHub;
use super::launch_book::LaunchBook;
use crate::agents::{registry, ChatBridge, LaunchContext};
use tauri::{AppHandle, Manager};

/// Il contratto chat dell'agente, se l'agente e' noto e lo dichiara.
fn bridge_of(agent_id: &str) -> Option<&'static dyn ChatBridge> {
    registry::find(agent_id).ok().and_then(|integration| integration.capabilities().chat_bridge)
}

/// Il terminale `tab_id` si aprira' con il lancio di `agent_id`: alla sua
/// apertura l'agente puo' prepararsi. Un agente senza chat non ha nulla da preparare.
pub fn stage_launch(app: &AppHandle, tab_id: &str, agent_id: &str) {
    if bridge_of(agent_id).is_some() {
        app.state::<ChatHub>().launches.stage(tab_id, agent_id);
    }
}

/// Il terminale del tab non si aprira' (l'apertura e' fallita prima di preparare
/// l'agente): la richiesta di lancio annunciata non deve restare per il prossimo tab omonimo.
pub fn discard_staged_launch(app: &AppHandle, tab_id: &str) {
    app.state::<ChatHub>().launches.unstage(tab_id);
}

/// Il terminale `owner` del tab sta per aprirsi: se ha annunciato un lancio,
/// l'agente si prepara con il contesto di `context` (costruito solo se serve)
/// e restituisce le variabili da aggiungere all'ambiente del terminale.
pub fn prepare_launch(
    app: &AppHandle,
    tab_id: &str,
    owner: u32,
    context: impl FnOnce() -> LaunchContext,
) -> Vec<(String, String)> {
    let hub = app.state::<ChatHub>();
    let Some(agent_id) = hub.launches.take_staged(tab_id) else { return Vec::new() };
    let Some(bridge) = bridge_of(&agent_id) else { return Vec::new() };
    prepared_env(&hub.launches, bridge, &agent_id, owner, &context())
}

/// Chiede all'agente di prepararsi. Il tab si ricorda anche se la preparazione
/// fallisce: l'agente puo' aver avviato qualcosa e a fine tab va fermato. Un
/// errore non ferma il terminale: parte senza chat.
fn prepared_env(
    book: &LaunchBook,
    bridge: &dyn ChatBridge,
    agent_id: &str,
    owner: u32,
    ctx: &LaunchContext,
) -> Vec<(String, String)> {
    book.record_prepared(&ctx.tab_id, agent_id, owner);
    bridge.prepare_launch(ctx).unwrap_or_else(|e| {
        log::warn!("chat: preparazione del lancio del tab {} non riuscita: {e}", ctx.tab_id);
        Vec::new()
    })
}

/// La riga di avvio da scrivere nel terminale del tab: quella riscritta
/// dall'agente che l'ha preparato, o `command` se nessuno l'ha preparato o se
/// non riesce a riscriverla (il lancio non si blocca mai).
pub fn launch_command(app: &AppHandle, tab_id: &str, command: &str) -> String {
    let Some(agent_id) = app.state::<ChatHub>().launches.prepared_by(tab_id) else { return command.to_string() };
    match bridge_of(&agent_id) {
        Some(bridge) => rewritten(bridge, tab_id, command),
        None => command.to_string(),
    }
}

fn rewritten(bridge: &dyn ChatBridge, tab_id: &str, command: &str) -> String {
    bridge.launch_command(tab_id, command).unwrap_or_else(|e| {
        log::warn!("chat: riga di avvio del tab {tab_id} non riscritta: {e}");
        command.to_string()
    })
}

/// Il terminale `owner` del tab e' finito: l'agente ferma cio' che ha avviato
/// per lui. Se il tab e' gia' stato riaperto (un'altra sessione l'ha preparato)
/// non si ferma nulla: il processo di supporto e' quello del terminale nuovo.
pub fn release_launch(app: &AppHandle, tab_id: &str, owner: u32) {
    let Some(agent_id) = app.state::<ChatHub>().launches.forget_owned_by(tab_id, owner) else { return };
    if let Some(bridge) = bridge_of(&agent_id) {
        bridge.release_launch(tab_id);
    }
}

/// L'app esce: ogni agente ferma cio' che ha avviato per i suoi tab.
pub fn release_all_launches(app: &AppHandle) {
    for (tab_id, agent_id) in app.state::<ChatHub>().launches.drain() {
        if let Some(bridge) = bridge_of(&agent_id) {
            bridge.release_launch(&tab_id);
        }
    }
}

/// Annuncia che il terminale `tab_id` si aprira' con il lancio di `agent_id`
/// (vedi il modulo). Il frontend lo chiama per gli avvii integrati e per il
/// loro ripristino; i Bot lo annunciano da se'.
#[tauri::command]
pub async fn chat_stage_launch(app: AppHandle, agent_id: String, tab_id: String) -> Result<(), String> {
    if !crate::ipc::is_valid_tab_id(&tab_id) {
        return Err("id tab non valido".to_string());
    }
    crate::blocking(move || {
        stage_launch(&app, &tab_id, &agent_id);
        Ok(())
    })
    .await
}

/// La riga di avvio da scrivere nel terminale `tab_id`, riscritta per la chat
/// se l'agente del tab l'ha preparata. Non fallisce per colpa dell'agente:
/// senza chat torna `command` com'e'. Blocca finche' l'agente e' pronto.
#[tauri::command]
pub async fn chat_launch_command(app: AppHandle, tab_id: String, command: String) -> Result<String, String> {
    if !crate::ipc::is_valid_tab_id(&tab_id) {
        return Err("id tab non valido".to_string());
    }
    crate::blocking(move || Ok(launch_command(&app, &tab_id, &command))).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::testing::FakeIntegration;
    use crate::platform::Target;

    fn ctx(tab: &str) -> LaunchContext {
        LaunchContext { tab_id: tab.to_string(), target: Target::Windows, dir: "C:/p".to_string(), env: Vec::new() }
    }

    #[test]
    fn the_base_behaviour_of_the_contract_changes_nothing() {
        let fake = FakeIntegration::full("fake");
        let book = LaunchBook::default();
        assert_eq!(prepared_env(&book, &fake, "fake", 1, &ctx("tab-1")), Vec::<(String, String)>::new());
        assert_eq!(rewritten(&fake, "tab-1", "fake --go"), "fake --go");
    }

    #[test]
    fn a_prepared_tab_is_remembered_with_its_agent_until_it_is_released() {
        let fake = FakeIntegration::full("fake");
        let book = LaunchBook::default();
        prepared_env(&book, &fake, "fake", 1, &ctx("tab-1"));
        assert_eq!(book.prepared_by("tab-1").as_deref(), Some("fake"));
        assert_eq!(book.forget("tab-1").as_deref(), Some("fake"));
        assert_eq!(book.prepared_by("tab-1"), None);
    }
}
