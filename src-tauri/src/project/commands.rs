//! Comandi Tauri del progetto, l'evento `project-update`, la lettura e la
//! registrazione di una proposta per i tool MCP. Le letture funzionano anche con il Progetto
//! spento (non creano file); le modifiche sono rifiutate. Ogni modifica emette
//! `project-update` con la vista aggiornata.

use super::error::ProjectError;
use super::files::projects_dir;
use super::links::TaskLinks;
use super::model::{BacklogKind, Project};
use super::outcomes::TaskOutcome;
use super::proposals::ProposalRequest;
use super::state::{ProjectState, PROPOSAL_ID_PREFIX};
use super::task_source::task_links;
use super::view::ProjectView;
use crate::store::data_dir;
use crate::validate::{ErrorCode, ValidationError};
use crate::workspaces::{now_millis, Workspace, WorkspaceStore, WORKSPACE_NOT_FOUND};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};

/// Evento verso il frontend a ogni modifica di un progetto (payload: `ProjectView`).
pub const PROJECT_UPDATE_EVENT: &str = "project-update";

#[tauri::command]
pub async fn project_get(app: AppHandle, workspace_id: String) -> Result<ProjectView, String> {
    crate::blocking(move || {
        let ws = workspace(&app, &workspace_id)?;
        let project = app.state::<ProjectState>().get(&projects_dir_of(&app)?, &ws.id)?;
        Ok(ProjectView::new(&ws, project))
    })
    .await
}

/// Approva o scarta una proposta. Approvando, le operazioni si rivalidano sullo
/// stato corrente, task collegati compresi: se non passano la proposta resta e
/// l'errore lo spiega.
#[tauri::command]
pub async fn project_proposal_decide(
    app: AppHandle,
    workspace_id: String,
    proposal_id: String,
    accept: bool,
) -> Result<ProjectView, String> {
    crate::blocking(move || {
        // Letti prima di prendere il progetto: la sorgente legge le board.
        let links = if accept { task_links(&app, &workspace_id) } else { TaskLinks::default() };
        let (_, view) = modify(&app, &workspace_id, |project, now| {
            if accept {
                project.approve_proposal(&proposal_id, &links, now)
            } else {
                project.discard_proposal(&proposal_id, now)
            }
        })?;
        Ok(view)
    })
    .await
}

/// Nuovo elemento del backlog dell'utente, in inbox.
#[tauri::command]
pub async fn project_backlog_add(
    app: AppHandle,
    workspace_id: String,
    kind: BacklogKind,
    title: String,
    body: String,
) -> Result<ProjectView, String> {
    crate::blocking(move || {
        let (_, view) = modify(&app, &workspace_id, |project, now| project.add_backlog_item(kind, &title, &body, now))?;
        Ok(view)
    })
    .await
}

#[tauri::command]
pub async fn project_backlog_close(
    app: AppHandle,
    workspace_id: String,
    item_id: String,
) -> Result<ProjectView, String> {
    crate::blocking(move || {
        let (_, view) = modify(&app, &workspace_id, |project, now| project.close_backlog_item(&item_id, now))?;
        Ok(view)
    })
    .await
}

/// Registra (o sostituisce) una proposta, validata sullo stato corrente e sui
/// task collegati della richiesta; ritorna il suo id. Per i tool MCP: gli
/// errori si leggono con `message_en`. Bloccante: va chiamata fuori dal main thread.
pub fn submit_proposal(app: &AppHandle, ws_id: &str, request: ProposalRequest) -> Result<String, ProjectError> {
    let state = app.state::<ProjectState>();
    let (id, _) = modify(app, ws_id, |project, now| {
        let id = state.next_id(PROPOSAL_ID_PREFIX, now);
        request.submit_to(project, id.clone(), now)?;
        Ok(id)
    })?;
    Ok(id)
}

/// Registra l'esito di un task concluso (completamento dell'obiettivo,
/// follow-up nell'inbox, eventi) con la stessa persistenza delle altre
/// modifiche, ed emette `project-update`. Rifiutata con il Progetto spento.
/// Cio' che non si e' potuto registrare (obiettivo rimosso, backlog pieno) va
/// nel log: non e' un errore del task. Bloccante: fuori dal main thread.
pub fn record_task_outcome(app: &AppHandle, ws_id: &str, outcome: &TaskOutcome) -> Result<(), ProjectError> {
    let (skipped, _) = modify(app, ws_id, |project, now| Ok(project.record_task_outcome(outcome, now)))?;
    for e in skipped {
        log::warn!("progetto {ws_id}: esito del task {} non registrato del tutto: {}", outcome.task_id, e.message_it());
    }
    Ok(())
}

/// Il progetto del workspace `ws_id` com'e' ora (anche con il Progetto spento:
/// non crea file). Bloccante la prima volta (legge il disco).
pub fn load(app: &AppHandle, ws_id: &str) -> Result<Project, String> {
    let ws = workspace(app, ws_id)?;
    app.state::<ProjectState>().get(&projects_dir_of(app)?, &ws.id)
}

/// Applica `f` al progetto di un workspace con il Progetto acceso, salva ed
/// emette l'evento se qualcosa e' cambiato.
fn modify<R>(
    app: &AppHandle,
    ws_id: &str,
    f: impl FnOnce(&mut Project, i64) -> Result<R, ValidationError>,
) -> Result<(R, ProjectView), ProjectError> {
    let ws = workspace(app, ws_id)?;
    if !ws.project_enabled {
        return Err(ValidationError::new(ErrorCode::ProjectDisabled).into());
    }
    let dir = projects_dir_of(app)?;
    let now = now_millis();
    let updated =
        app.state::<ProjectState>().update(&dir, &ws.id, |project| f(project, now).map_err(ProjectError::from))?;
    let view = ProjectView::new(&ws, updated.project);
    if updated.changed {
        emit_update(app, &view);
    }
    Ok((updated.value, view))
}

/// Il workspace `id`: il progetto esiste finche' esiste il workspace, niente
/// file orfani per id inventati o workspace appena rimossi.
fn workspace(app: &AppHandle, id: &str) -> Result<Workspace, String> {
    app.state::<WorkspaceStore>().find(id).ok_or_else(|| WORKSPACE_NOT_FOUND.to_string())
}

fn projects_dir_of(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(projects_dir(&data_dir(app)?))
}

fn emit_update(app: &AppHandle, view: &ProjectView) {
    if let Err(e) = app.emit(PROJECT_UPDATE_EVENT, view) {
        log::error!("progetto: evento {PROJECT_UPDATE_EVENT} non inviato: {e}");
    }
}

/// Il workspace `ws_id` e' stato rimosso: via il suo progetto e il suo file,
/// come la sua board. Gli errori sono nel log: la rimozione del workspace e'
/// gia' avvenuta.
pub fn forget_workspace(app: &AppHandle, ws_id: &str) {
    match data_dir(app) {
        Ok(dir) => app.state::<ProjectState>().forget(&projects_dir(&dir), ws_id),
        Err(e) => log::error!("progetto {ws_id}: cartella dati non disponibile, file non eliminato: {e}"),
    }
}
