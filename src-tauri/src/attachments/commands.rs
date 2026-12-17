//! Comandi Tauri degli allegati della chat (fase 4a): caricare un file nello
//! staging (dal dialog o dai byte di un incolla o di un trascinamento),
//! toglierlo prima dell'invio, elencare gli allegati di una sessione, leggerne
//! l'anteprima e dimenticare la sessione chiusa. La consegna alla sessione
//! (`storage::Claimed`) la fa `chat_send`, insieme al messaggio.
//!
//! Ogni comando ha un nucleo puro sulla radice (`*_in`), provato nei test; i
//! comandi aggiungono solo la radice dell'app e il thread bloccante.

use super::{app, layout, mime, storage, validate_ids, Attachment, ATTACHMENT_SIZE_MAX};
use base64::Engine;
use serde::Serialize;
use std::path::Path;
use tauri::AppHandle;
use ts_rs::TS;

/// L'anteprima di un'immagine allegata, pronta per un `data:` URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AttachmentPreview {
    pub mime: String,
    pub data_base64: String,
}

const NOT_AN_IMAGE: &str = "l'anteprima c'è solo per le immagini";
const INVALID_PATH: &str = "percorso del file non valido";

/// Le immagini che hanno un'anteprima. Niente SVG: e' un documento, non una bitmap.
fn previewable(mime: &str) -> bool {
    mime.starts_with("image/") && mime != "image/svg+xml"
}

/// Il limite in caratteri base64 di un allegato (4 caratteri ogni 3 byte, piu' il riempimento).
fn base64_limit() -> usize {
    (ATTACHMENT_SIZE_MAX as usize).div_ceil(3) * 4
}

/// Mette nello staging il file scelto dall'utente con il dialog del sistema.
pub fn stage_file_in(root: &Path, id: &str, path: &str) -> Result<Attachment, String> {
    let source = Path::new(path);
    if path.trim().is_empty() || !source.is_absolute() {
        return Err(INVALID_PATH.to_string());
    }
    storage::stage_file(root, id, source)
}

/// Mette nello staging i byte (in base64) di un file senza percorso: immagine
/// incollata o file trascinato nella chat. La lunghezza si controlla prima di
/// decodificare: un testo enorme non occupa memoria due volte.
pub fn stage_base64_in(root: &Path, id: &str, name: &str, data_base64: &str) -> Result<Attachment, String> {
    if data_base64.len() > base64_limit() {
        return Err(super::too_large(name));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_base64.as_bytes())
        .map_err(|_| "contenuto dell'allegato non valido".to_string())?;
    storage::stage_bytes(root, id, name, &bytes)
}

/// Toglie dallo staging gli allegati tolti dal composer prima dell'invio.
pub fn discard_in(root: &Path, ids: &[String]) -> Result<(), String> {
    validate_ids(ids)?;
    storage::discard_staged(root, ids);
    Ok(())
}

/// L'anteprima di un'immagine: nello staging (`session` assente) o gia'
/// inviata nella sessione.
pub fn preview_in(root: &Path, session: Option<&str>, id: &str) -> Result<AttachmentPreview, String> {
    let (file, attachment) = match session {
        None => {
            // `staged` accetta solo una cartella con un unico file dal nome gia' ripulito.
            let attachment = storage::staged(root, id)?;
            (layout::staged_dir(root, id)?.join(&attachment.name), attachment)
        }
        Some(session) => {
            let path = storage::stored_path(root, session, id)?;
            let attachment = storage::list(root, session)?
                .into_iter()
                .find(|a| a.id == id)
                .ok_or_else(|| storage::NOT_FOUND.to_string())?;
            (path, attachment)
        }
    };
    if !previewable(&attachment.mime) {
        return Err(NOT_AN_IMAGE.to_string());
    }
    let bytes = storage::read(&file)?;
    let head = &bytes[..bytes.len().min(mime::HEAD_LEN)];
    // Il tipo si rileva di nuovo sul contenuto letto: un file cambiato nel frattempo non passa per immagine.
    let detected = mime::detect(&attachment.name, head);
    if !previewable(detected) {
        return Err(NOT_AN_IMAGE.to_string());
    }
    Ok(AttachmentPreview {
        mime: detected.to_string(),
        data_base64: base64::engine::general_purpose::STANDARD.encode(bytes),
    })
}

/// Toglie gli allegati di una sessione chiusa dall'utente.
pub fn forget_session_in(root: &Path, session: &str) -> Result<(), String> {
    layout::session_dir(root, session)?;
    storage::forget_session(root, session);
    Ok(())
}

// fase 4a: chat — comandi Tauri.

/// Carica nello staging un file scelto con il dialog del sistema.
#[tauri::command]
pub async fn attachments_stage_file(app: AppHandle, path: String) -> Result<Attachment, String> {
    crate::blocking(move || {
        let (root, id) = app::prepare_staging(&app)?;
        stage_file_in(&root, &id, &path)
    })
    .await
}

/// Carica nello staging i byte di un file incollato o trascinato.
#[tauri::command]
pub async fn attachments_stage_bytes(app: AppHandle, name: String, data_base64: String) -> Result<Attachment, String> {
    crate::blocking(move || {
        let (root, id) = app::prepare_staging(&app)?;
        stage_base64_in(&root, &id, &name, &data_base64)
    })
    .await
}

/// Toglie dallo staging gli allegati che l'utente ha rimosso dal composer.
#[tauri::command]
pub async fn attachments_discard(app: AppHandle, ids: Vec<String>) -> Result<(), String> {
    crate::blocking(move || discard_in(&app::root(&app)?, &ids)).await
}

/// Gli allegati gia' inviati in una sessione.
#[tauri::command]
pub async fn attachments_list(app: AppHandle, session: String) -> Result<Vec<Attachment>, String> {
    crate::blocking(move || storage::list(&app::root(&app)?, &session)).await
}

/// L'anteprima di un'immagine allegata, nello staging o nella sessione.
#[tauri::command]
pub async fn attachments_preview(
    app: AppHandle,
    session: Option<String>,
    id: String,
) -> Result<AttachmentPreview, String> {
    crate::blocking(move || preview_in(&app::root(&app)?, session.as_deref(), &id)).await
}

/// Toglie gli allegati della sessione (il tab e' stato chiuso).
#[tauri::command]
pub async fn attachments_forget_session(app: AppHandle, session: String) -> Result<(), String> {
    crate::blocking(move || forget_session_in(&app::root(&app)?, &session)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    fn temp_root(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cc-attachments-cmd-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn b64(bytes: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    #[test]
    fn bytes_are_staged_from_base64_with_a_safe_name() {
        let root = temp_root("bytes");
        let a = stage_base64_in(&root, "att-1-1", "..\\incollata.png", &b64(PNG)).unwrap();
        assert_eq!((a.name.as_str(), a.mime.as_str(), a.size), ("incollata.png", "image/png", PNG.len() as u64));
        assert!(stage_base64_in(&root, "att-1-2", "x.png", "non base64!").unwrap_err().contains("non valido"));
        assert!(stage_base64_in(&root, "att-1-3", "..", &b64(b"x")).is_err());
        assert!(stage_base64_in(&root, "../x", "x.txt", &b64(b"x")).is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn oversized_base64_is_rejected_before_decoding() {
        let root = temp_root("big");
        let huge = "A".repeat(base64_limit() + 4);
        assert!(stage_base64_in(&root, "att-1-1", "big.bin", &huge).unwrap_err().contains("10 MB"));
        assert!(!root.exists(), "nessuna cartella per un allegato rifiutato");
    }

    #[test]
    fn files_are_staged_only_from_absolute_paths() {
        let root = temp_root("file");
        let source_dir = temp_root("file-src");
        fs::create_dir_all(&source_dir).unwrap();
        let source = source_dir.join("log console.txt");
        fs::write(&source, b"errore").unwrap();
        let a = stage_file_in(&root, "att-1-1", &source.display().to_string()).unwrap();
        assert_eq!((a.name.as_str(), a.mime.as_str()), ("log console.txt", "text/plain"));
        for bad in ["", "  ", "relativo.txt", "../x.txt"] {
            assert_eq!(stage_file_in(&root, "att-1-2", bad).unwrap_err(), INVALID_PATH, "{bad:?}");
        }
        let not_a_file = stage_file_in(&root, "att-1-3", &source_dir.display().to_string()).unwrap_err();
        assert!(not_a_file.contains("non è un file"), "{not_a_file}");
        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&source_dir).unwrap();
    }

    #[test]
    fn removed_attachments_leave_the_staging() {
        let root = temp_root("discard");
        stage_base64_in(&root, "att-1-1", "a.txt", &b64(b"a")).unwrap();
        discard_in(&root, &["att-1-1".to_string()]).unwrap();
        assert!(storage::staged(&root, "att-1-1").is_err());
        assert!(discard_in(&root, &["../x".to_string()]).is_err());
        // Gia' assente: non e' un errore.
        discard_in(&root, &["att-1-1".to_string()]).unwrap();
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn previews_exist_only_for_images_in_staging_and_in_the_session() {
        let root = temp_root("preview");
        stage_base64_in(&root, "att-1-1", "shot.png", &b64(PNG)).unwrap();
        stage_base64_in(&root, "att-1-2", "nota.txt", &b64(b"ciao")).unwrap();
        stage_base64_in(&root, "att-1-3", "disegno.svg", &b64(b"<svg/>")).unwrap();
        let staged = preview_in(&root, None, "att-1-1").unwrap();
        assert_eq!(staged, AttachmentPreview { mime: "image/png".to_string(), data_base64: b64(PNG) });
        assert_eq!(preview_in(&root, None, "att-1-2").unwrap_err(), NOT_AN_IMAGE);
        assert_eq!(preview_in(&root, None, "att-1-3").unwrap_err(), NOT_AN_IMAGE);

        storage::Claimed::take(&root, "tab-1", &["att-1-1".to_string(), "att-1-2".to_string()]).unwrap();
        assert_eq!(preview_in(&root, Some("tab-1"), "att-1-1").unwrap().data_base64, b64(PNG));
        assert_eq!(preview_in(&root, Some("tab-1"), "att-1-2").unwrap_err(), NOT_AN_IMAGE);
        assert!(preview_in(&root, Some("tab-2"), "att-1-1").is_err());
        assert!(preview_in(&root, Some("../tab-1"), "att-1-1").is_err());
        assert!(preview_in(&root, None, "../att").is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn forgetting_a_session_removes_only_its_folder() {
        let root = temp_root("forget");
        for (session, id) in [("tab-1", "att-1-1"), ("tab-2", "att-1-2")] {
            stage_base64_in(&root, id, "a.txt", &b64(b"a")).unwrap();
            storage::Claimed::take(&root, session, &[id.to_string()]).unwrap();
        }
        forget_session_in(&root, "tab-1").unwrap();
        assert!(storage::list(&root, "tab-1").unwrap().is_empty());
        assert_eq!(storage::list(&root, "tab-2").unwrap().len(), 1);
        assert!(forget_session_in(&root, "..").is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
