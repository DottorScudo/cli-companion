//! Comandi Tauri della favicon e i due agganci al ciclo di vita del workspace
//! (rimozione e cambio di cartella). Il lavoro bloccante sta in `crate::blocking`.

use super::cache::{self, favicons_dir, WorkspaceFavicon};
use super::candidates::{bases, plan};
use super::local::FsSource;
use super::search::{search, Found};
use super::state::{update_for, FaviconState, Update};
use super::wsl::snapshot;
use crate::files::{LocalFileSystem, Root};
use crate::platform::Target;
use crate::store::data_dir;
use crate::workspaces::{Workspace, WorkspaceStore, WORKSPACE_NOT_FOUND};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

fn workspace(app: &AppHandle, workspace_id: &str) -> Result<Workspace, String> {
    app.state::<WorkspaceStore>().find(workspace_id).ok_or_else(|| WORKSPACE_NOT_FOUND.to_string())
}

fn cache_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(favicons_dir(&data_dir(app)?))
}

/// La favicon salvata del workspace, senza cercarla: risponde subito.
#[tauri::command]
pub async fn workspace_favicon(app: AppHandle, workspace_id: String) -> Result<Option<WorkspaceFavicon>, String> {
    crate::blocking(move || {
        workspace(&app, &workspace_id)?;
        cache::load(&cache_dir(&app)?, &workspace_id)
    })
    .await
}

/// Cerca la favicon nel progetto, aggiorna la copia salvata e la restituisce. Un
/// workspace archiviato o cercato da pochi secondi risponde con la copia salvata; se il
/// progetto non si raggiunge (disco scollegato, distro che non parte) la copia resta.
#[tauri::command]
pub async fn refresh_workspace_favicon(
    app: AppHandle,
    workspace_id: String,
) -> Result<Option<WorkspaceFavicon>, String> {
    crate::blocking(move || {
        let state = app.state::<FaviconState>();
        // Prima del workspace: una rimozione o uno spostamento da qui in poi annulla la scrittura.
        let generation = state.generation(&workspace_id);
        let ws = workspace(&app, &workspace_id)?;
        let dir = cache_dir(&app)?;
        let cached = cache::load(&dir, &ws.id)?;
        if ws.archived || state.recently_checked(&ws.id) {
            return Ok(cached);
        }
        let found = find(&ws);
        let outcome = state.commit(&ws.id, generation, || match found {
            Ok(found) => {
                let update = update_for(cached.as_ref(), found.as_ref());
                apply(&dir, &ws.id, cached, update)
            }
            Err(e) => {
                log::warn!("favicon {}: progetto non raggiungibile, resta quella salvata: {e}", ws.id);
                Ok(cached)
            }
        });
        match outcome {
            Some(result) => result,
            // Invalidata durante la ricerca: vale quella che c'e' ora (di solito nessuna).
            None => cache::load(&dir, &ws.id),
        }
    })
    .await
}

/// Cerca la favicon nel progetto: `std::fs` su Windows, un solo `wsl.exe` su WSL.
fn find(ws: &Workspace) -> Result<Option<Found>, String> {
    let plan = plan(&bases(ws));
    match ws.target()? {
        Target::Windows => {
            let root = Root { kind: ws.kind, dir: ws.path.clone() };
            Ok(search(&FsSource::open(&LocalFileSystem, root)?, &plan))
        }
        Target::Wsl { .. } => Ok(search(&snapshot(ws, &plan)?, &plan)),
    }
}

/// Applica `update` alla cache e restituisce la favicon che vale da ora.
fn apply(
    dir: &Path,
    workspace_id: &str,
    cached: Option<WorkspaceFavicon>,
    update: Update,
) -> Result<Option<WorkspaceFavicon>, String> {
    match update {
        Update::Unchanged => Ok(cached),
        Update::Save(favicon) => {
            cache::save(dir, workspace_id, &favicon)?;
            Ok(Some(favicon))
        }
        Update::Remove => {
            cache::delete(dir, workspace_id)?;
            Ok(None)
        }
    }
}

/// Il workspace `workspace_id` e' stato rimosso o collegato a un'altra cartella: la sua
/// favicon salvata si cancella e le ricerche in corso non la riscrivono. Gli errori sono
/// nel log: l'operazione sul workspace e' gia' avvenuta.
pub fn invalidate(app: &AppHandle, workspace_id: &str) {
    let result = cache_dir(app)
        .and_then(|dir| app.state::<FaviconState>().invalidate(workspace_id, || cache::delete(&dir, workspace_id)));
    if let Err(e) = result {
        log::error!("favicon {workspace_id}: copia salvata non cancellata: {e}");
    }
}
