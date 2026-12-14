//! I file del progetto: `<app_data>/projects/<workspace_id>.json`, nella busta
//! di `store` (migrazioni, backup dei file corrotti, scrittura atomica).
//! Separati dalle board: il progetto non tocca la coda dei task.

use super::model::Project;
use crate::store::{adopt_envelope, JsonFile, Migration};
use crate::validate::valid_workspace_id;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Cartella dei progetti dentro la cartella dati dell'app.
const PROJECTS_DIR: &str = "projects";

/// Catena di migrazioni dei file dei progetti: un passo in coda per ogni cambio di formato.
static STEPS: [Migration; 1] = [adopt_envelope];

/// La cartella dei progetti.
pub fn projects_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(PROJECTS_DIR)
}

/// Il `JsonFile` del progetto di `ws_id`, che deve essere un id valido (non
/// esce dalla cartella). Va tenuto vivo finche' il progetto e' in memoria:
/// ricorda se il file su disco non si e' potuto leggere (e non va sovrascritto).
pub fn project_file(ws_id: &str) -> Result<JsonFile<Project>, String> {
    if !valid_workspace_id(ws_id) {
        return Err(format!("id workspace non valido: {ws_id}"));
    }
    Ok(JsonFile::named(format!("{ws_id}.json"), &STEPS))
}

/// Cancella il file del progetto; un file gia' assente non e' un errore. Gli
/// altri errori sono nel log.
pub fn delete(dir: &Path, file: &JsonFile<Project>) {
    let path = dir.join(file.name());
    match std::fs::remove_file(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => log::error!("progetto: impossibile eliminare {}: {e}", path.display()),
    }
}
