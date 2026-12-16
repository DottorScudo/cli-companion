//! Pulizia, all'avvio, dei dati delle funzioni tolte nella 0.32: Agents HUB,
//! connettori e segretari. L'app non li legge piu'; chi aggiorna dalla 0.31 non
//! deve trovare errori ne' perdere dati senza saperlo. Idempotente: cio' che non
//! c'e' piu' non si tocca, quindi dal secondo avvio non succede nulla.
//!
//! - `hub_settings.json`, `connectors.json` e i file `.json` di `threads/` e di
//!   `connector_state/`: copiati in un backup datato accanto all'originale
//!   (`store::preserve`, `<nome>.bak-<data>`), poi l'originale si cancella. Se
//!   la copia fallisce l'originale resta e si riprova al prossimo avvio. Niente
//!   avviso all'utente (non e' un file danneggiato: niente `set_aside`).
//! - `hub_attachments/`: svuotata e rimossa (gli allegati dei thread).
//! - Portachiavi: il conto della API key dei segretari e quelli dei segreti dei
//!   connettori (`connector-<istanza>-<slot>`, istanze lette da `connectors.json`
//!   prima del backup). Solo se c'era qualcosa dell'HUB o dei connettori, in
//!   background e best-effort: su Linux passa dal Secret Service, che puo'
//!   mancare o essere bloccato; un errore e' una riga nel log e l'avvio prosegue.
//!
//! Il downgrade non e' supportato: chi torna alla 0.31 trova l'HUB vuoto. Questo
//! modulo, `secrets` e il crate `keyring` si tolgono nella 0.33.

use crate::secrets::{OsKeyring, SecretStore};
use crate::store::preserve;
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// Impostazioni dell'Agents HUB e dei segretari.
const HUB_SETTINGS: &str = "hub_settings.json";
/// Thread dell'HUB, un file per canale.
const THREADS_DIR: &str = "threads";
/// Allegati dei messaggi dei thread.
const HUB_ATTACHMENTS_DIR: &str = "hub_attachments";
/// Istanze, regole e collegamenti dei connettori.
const CONNECTORS: &str = "connectors.json";
/// Stato (cursori) delle istanze dei connettori, un file per istanza.
const CONNECTOR_STATE_DIR: &str = "connector_state";
/// Conto della API key del provider dei segretari (servizio `cli-companion`).
const HUB_API_KEY_ACCOUNT: &str = "hub-provider-api-key";
/// Gli slot del portachiavi dei connettori della 0.31: `client_secret` e
/// `refresh_token` di Gmail, `bot_token` di Telegram. Si tolgono tutti da ogni
/// istanza: uno che non c'e' non e' un errore.
const CONNECTOR_SLOTS: [&str; 3] = ["client_secret", "refresh_token", "bot_token"];
/// Lunghezza massima dell'id di un'istanza (`con-<ms>-<n>`).
const INSTANCE_ID_MAX: usize = 64;

/// Il passo all'avvio: file subito (sono pochi e locali), portachiavi in background.
pub fn run_at_startup(app: &tauri::App) {
    let dir = match crate::store::data_dir(app.handle()) {
        Ok(dir) => dir,
        Err(e) => {
            log::error!("cartella dati non disponibile, dati di HUB e connettori non ripuliti: {e}");
            return;
        }
    };
    let accounts = retire(&dir, Utc::now());
    if !accounts.is_empty() {
        tauri::async_runtime::spawn_blocking(move || forget_secrets(&OsKeyring, &accounts));
    }
}

/// Mette da parte i file di HUB e connettori nella cartella dati `dir` e
/// restituisce i conti del portachiavi da togliere (vuoto se non c'era nulla).
pub(crate) fn retire(dir: &Path, now: DateTime<Utc>) -> Vec<String> {
    // Le istanze prima del backup: dopo `connectors.json` non c'e' piu'.
    let instances = connector_instances(&dir.join(CONNECTORS));
    let hub_settings = retire_file(dir, HUB_SETTINGS, now);
    let threads = retire_json_files(&dir.join(THREADS_DIR), now);
    let attachments = remove_dir(&dir.join(HUB_ATTACHMENTS_DIR));
    retire_file(dir, CONNECTORS, now);
    retire_json_files(&dir.join(CONNECTOR_STATE_DIR), now);
    let mut accounts = Vec::new();
    if hub_settings || threads || attachments {
        accounts.push(HUB_API_KEY_ACCOUNT.to_string());
    }
    for id in &instances {
        accounts.extend(CONNECTOR_SLOTS.iter().map(|slot| format!("connector-{id}-{slot}")));
    }
    accounts
}

/// Gli id delle istanze in `connectors.json` (con o senza la busta di `store`).
/// File assente o illeggibile: nessuna (con una riga nel log); un id che non ha
/// la forma di un id dell'app si salta.
fn connector_instances(path: &Path) -> Vec<String> {
    let raw = match fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == ErrorKind::NotFound => return Vec::new(),
        Err(e) => {
            log::warn!("connectors.json illeggibile, segreti dei connettori non rimossi: {e}");
            return Vec::new();
        }
    };
    let value: Value = match serde_json::from_str(&raw) {
        Ok(value) => value,
        Err(e) => {
            log::warn!("connectors.json non valido, segreti dei connettori non rimossi: {e}");
            return Vec::new();
        }
    };
    let data = if value.get("schema_version").is_some() { &value["data"] } else { &value };
    let Some(instances) = data.get("instances").and_then(Value::as_array) else {
        return Vec::new();
    };
    instances
        .iter()
        .filter_map(|i| i.get("id").and_then(Value::as_str))
        .filter(|id| valid_instance_id(id))
        .map(str::to_string)
        .collect()
}

fn valid_instance_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= INSTANCE_ID_MAX
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Copia `dir/name` in un backup datato e cancella l'originale. `true` se il
/// file c'era (anche se la copia e' fallita: in quel caso resta dov'e').
fn retire_file(dir: &Path, name: &str, now: DateTime<Utc>) -> bool {
    let path = dir.join(name);
    if !path.is_file() {
        return false;
    }
    match preserve(dir, name, now) {
        Ok(backup) => match fs::remove_file(&path) {
            Ok(()) => log::info!("{name}: funzione tolta nella 0.32, copia in {backup}"),
            Err(e) => log::error!("{name}: copiato in {backup} ma non eliminato: {e}"),
        },
        Err(e) => log::error!("{name}: backup non riuscito, il file resta: {e}"),
    }
    true
}

/// `retire_file` per ogni file `.json` della cartella (i backup gia' fatti
/// finiscono in `.bak-...` e si saltano). `true` se ce n'era almeno uno.
fn retire_json_files(dir: &Path, now: DateTime<Utc>) -> bool {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return false,
        Err(e) => {
            log::error!("{} illeggibile: {e}", dir.display());
            return false;
        }
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".json"))
        .collect();
    names.sort();
    let mut found = false;
    for name in names {
        found |= retire_file(dir, &name, now);
    }
    found
}

/// Svuota e rimuove la cartella. `true` se c'era.
fn remove_dir(path: &Path) -> bool {
    match fs::remove_dir_all(path) {
        Ok(()) => {
            log::info!("{}: funzione tolta nella 0.32, cartella rimossa", path.display());
            true
        }
        Err(e) if e.kind() == ErrorKind::NotFound => false,
        Err(e) => {
            log::error!("{} non rimossa: {e}", path.display());
            true
        }
    }
}

/// Toglie i conti dal portachiavi. Al primo errore si ferma (il portachiavi
/// manca o e' bloccato: gli altri fallirebbero allo stesso modo, magari dopo
/// un'attesa) con una riga nel log.
fn forget_secrets(store: &dyn SecretStore, accounts: &[String]) {
    for (done, account) in accounts.iter().enumerate() {
        if let Err(e) = store.delete(account) {
            log::warn!(
                "segreti di HUB e connettori non rimossi dal portachiavi ({} di {}): {e}",
                accounts.len() - done,
                accounts.len()
            );
            return;
        }
    }
    log::info!("segreti di HUB e connettori tolti dal portachiavi ({} conti)", accounts.len());
}

#[cfg(test)]
mod tests;
