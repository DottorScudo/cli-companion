//! La sorgente dei task collegati agli obiettivi. Le board le possiede
//! `automation`, da cui `project` non dipende: `lib.rs` registra qui la
//! funzione che le legge (`automation::goal_tasks`), come fa l'Agents HUB con
//! le viste delle board.

use super::links::TaskLinks;
use std::sync::OnceLock;
use tauri::{AppHandle, Manager};

/// I task della board del workspace che portano un obiettivo.
pub type TaskSource = fn(&AppHandle, &str) -> TaskLinks;

/// Stato Tauri: la sorgente, registrata una volta all'avvio.
#[derive(Default)]
pub struct ProjectTasks(OnceLock<TaskSource>);

/// Registra la sorgente dei task collegati (una volta, all'avvio).
pub fn set_task_source(app: &AppHandle, source: TaskSource) {
    if app.state::<ProjectTasks>().0.set(source).is_err() {
        log::warn!("progetto: sorgente dei task gia' registrata, tengo la prima");
    }
}

/// I task collegati agli obiettivi del workspace `ws_id`. Legge le board: da
/// chiamare fuori dal lock del progetto.
pub(super) fn task_links(app: &AppHandle, ws_id: &str) -> TaskLinks {
    match app.state::<ProjectTasks>().0.get() {
        Some(source) => source(app, ws_id),
        None => {
            log::error!("progetto: sorgente dei task non registrata, collegamenti ignorati");
            TaskLinks::default()
        }
    }
}
