//! Predefiniti dei nuovi workspace (preferenza dell'app): tetto dei permessi dei
//! worker e consegna, copiati nel workspace quando lo si aggiunge. Da quel
//! momento si cambiano solo nel workspace: nessun collegamento resta tra i due.
//! Persistenza in `workspace_defaults.json` tramite `store`; un file assente o
//! illeggibile vale i valori di fabbrica.
//!
//! Non c'entra con l'avvio predefinito dei terminali (`Workspace.default_launch`,
//! che eredita da `launch_settings.json` e che `bots::launch_refs` azzera quando
//! un Bot sparisce): quello resta un riferimento vivo, questi sono una copia.

use super::delivery::Delivery;
use super::model::Workspace;
use super::validate::parse_worker_permission;
use super::worker_settings::{permission_format, DEFAULT_WORKER_PERMISSION};
use crate::agents::PermissionMode;
use crate::platform::TargetKind;
use crate::store::{adopt_envelope, data_dir, JsonFile, JsonStore};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct WorkspaceDefaults {
    #[serde(with = "permission_format")]
    #[ts(as = "PermissionMode")]
    pub worker_permission: PermissionMode,
    pub delivery: Delivery,
}

impl Default for WorkspaceDefaults {
    fn default() -> Self {
        Self { worker_permission: DEFAULT_WORKER_PERMISSION, delivery: Delivery::default() }
    }
}

impl WorkspaceDefaults {
    /// Un workspace appena aggiunto, con la sua copia dei predefiniti. La
    /// consegna si normalizza anche qui: il file puo' essere stato scritto a mano.
    pub(super) fn new_workspace(&self, id: String, name: String, kind: TargetKind, path: String) -> Workspace {
        let mut ws = Workspace::new(id, name, kind, path);
        ws.worker.permission = self.worker_permission;
        ws.delivery = self.delivery.normalized();
        ws
    }
}

static DEFAULTS_FILE: JsonFile<WorkspaceDefaults> = JsonFile::new("workspace_defaults.json", &[adopt_envelope]);

pub type WorkspaceDefaultsStore = JsonStore<WorkspaceDefaults>;

pub fn new_defaults_store() -> WorkspaceDefaultsStore {
    JsonStore::new(&DEFAULTS_FILE)
}

pub fn load_defaults_from_disk(app: &tauri::App) {
    match data_dir(app.handle()) {
        Ok(dir) => app.state::<WorkspaceDefaultsStore>().load(&dir),
        Err(e) => log::error!("cartella dati non disponibile, predefiniti dei workspace non caricati: {e}"),
    }
}

#[tauri::command]
pub fn get_workspace_defaults(state: State<WorkspaceDefaultsStore>) -> WorkspaceDefaults {
    state.get()
}

#[tauri::command]
pub async fn set_default_worker_permission(app: AppHandle, mode: String) -> Result<WorkspaceDefaults, String> {
    crate::blocking(move || {
        let mode = parse_worker_permission(&mode)?;
        update(&app, |d| d.worker_permission = mode)
    })
    .await
}

#[tauri::command]
pub async fn set_default_delivery(app: AppHandle, delivery: Delivery) -> Result<WorkspaceDefaults, String> {
    crate::blocking(move || update(&app, |d| d.delivery = delivery.normalized())).await
}

/// Applica `f`, salva e solo poi aggiorna la memoria.
fn update(app: &AppHandle, f: impl FnOnce(&mut WorkspaceDefaults)) -> Result<WorkspaceDefaults, String> {
    let dir = data_dir(app)?;
    app.state::<WorkspaceDefaultsStore>().update(&dir, |d| {
        f(d);
        Ok(())
    })
}

#[cfg(test)]
mod tests;
