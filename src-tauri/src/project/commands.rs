//! Comandi Tauri del progetto, l'evento `project-update` e la registrazione di
//! una proposta per i tool MCP. Le letture funzionano anche con il Progetto
//! spento (non creano file); le modifiche sono rifiutate. Ogni modifica emette
//! `project-update` con la vista aggiornata.

use super::error::ProjectError;
use super::files::projects_dir;
use super::model::{BacklogKind, Project, ProjectAuthor};
use super::ops::ProjectOp;
use super::proposals::NewProposal;
use super::state::{ProjectState, PROPOSAL_ID_PREFIX};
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
/// stato corrente: se non passano la proposta resta e l'errore lo spiega.
#[tauri::command]
pub async fn project_proposal_decide(
    app: AppHandle,
    workspace_id: String,
    proposal_id: String,
    accept: bool,
) -> Result<ProjectView, String> {
    crate::blocking(move || {
        let (_, view) = modify(&app, &workspace_id, |project, now| {
            if accept {
                project.approve_proposal(&proposal_id, now)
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

/// Una proposta da registrare per conto di un task o del PM.
#[derive(Debug, Clone)]
pub struct ProposalRequest {
    pub author: ProjectAuthor,
    pub reason: String,
    pub operations: Vec<ProjectOp>,
    /// Id della proposta in attesa da sostituire.
    pub replaces: Option<String>,
}

/// Registra (o sostituisce) una proposta, validata sullo stato corrente;
/// ritorna il suo id. Per i tool MCP: gli errori si leggono con `message_en`.
/// Bloccante: va chiamata fuori dal main thread.
#[expect(dead_code, reason = "lo usera' il tool MCP delle proposte di progetto")]
pub fn submit_proposal(app: &AppHandle, ws_id: &str, request: ProposalRequest) -> Result<String, ProjectError> {
    let ProposalRequest { author, reason, operations, replaces } = request;
    let state = app.state::<ProjectState>();
    let (id, _) = modify(app, ws_id, |project, now| {
        let id = state.next_id(PROPOSAL_ID_PREFIX, now);
        project.submit_proposal(
            NewProposal { id: id.clone(), author, reason, operations },
            replaces.as_deref(),
            now,
        )?;
        Ok(id)
    })?;
    Ok(id)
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
