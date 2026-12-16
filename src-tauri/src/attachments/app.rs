//! Gli allegati nell'app: la radice in `<app_data>/attachments/`, lo staging
//! pronto per un caricamento e la pulizia dello staging all'avvio. I comandi
//! Tauri della chat (fase 4) passano da qui.

use super::{layout, next_id, storage};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tauri::AppHandle;

/// Dopo quanto un allegato caricato e mai inviato si toglie dallo staging.
const STAGING_TTL: Duration = Duration::from_secs(24 * 60 * 60);

/// La radice degli allegati nella cartella dati dell'app (non la crea).
pub fn root(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(layout::root_in(&crate::store::data_dir(app)?))
}

/// La radice degli allegati, dopo aver tolto lo staging scaduto, e un id nuovo
/// per il prossimo caricamento. Bloccante.
pub fn prepare_staging(app: &AppHandle) -> Result<(PathBuf, String), String> {
    let root = root(app)?;
    purge_expired(&root, SystemTime::now());
    Ok((root, next_id(chrono::Utc::now().timestamp_millis())))
}

/// Toglie dallo staging gli allegati di un avvio precedente (mai inviati: il
/// frontend li ha persi con la chiusura), in background. Senza staging non
/// succede nulla e non crea cartelle.
pub fn purge_staging_in_background(app: &AppHandle) {
    let app = app.clone();
    let started = SystemTime::now();
    tauri::async_runtime::spawn_blocking(move || match root(&app) {
        Ok(root) => storage::purge_staging(&root, started),
        Err(e) => log::error!("allegati: staging non ripulito: {e}"),
    });
}

/// Toglie dallo staging gli allegati piu' vecchi di `STAGING_TTL` rispetto a `now`.
fn purge_expired(root: &Path, now: SystemTime) {
    if let Some(cutoff) = now.checked_sub(STAGING_TTL) {
        storage::purge_staging(root, cutoff);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_uploads_older_than_the_ttl_expire() {
        let root = std::env::temp_dir().join(format!("cc-attachments-ttl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        storage::stage_bytes(&root, "att-1-1", "a.txt", b"a").unwrap();
        purge_expired(&root, SystemTime::now() + STAGING_TTL - Duration::from_secs(60));
        assert!(storage::staged(&root, "att-1-1").is_ok(), "non ancora scaduto");
        purge_expired(&root, SystemTime::now() + STAGING_TTL + Duration::from_secs(60));
        assert!(storage::staged(&root, "att-1-1").is_err(), "scaduto");
        fs::remove_dir_all(&root).unwrap();
    }
}
