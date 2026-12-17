//! La copia su disco della favicon di un workspace: `<data_dir>/favicons/<workspace_id>.json`,
//! con il percorso di origine, il tipo, l'impronta (SHA-256) che fa da marcatore di
//! cambiamento e i byte in base64. E' una cache: un file illeggibile vale "nessuna favicon"
//! e la ricerca successiva lo riscrive. Mai in `workspaces.json`.

use super::image::{sniff, MAX_ICON_BYTES};
use super::search::Found;
use crate::store::write_atomic;
use crate::validate::valid_workspace_id;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use ts_rs::TS;

/// Cartella delle favicon nella cartella dati dell'app.
const FAVICONS_DIR: &str = "favicons";
const CACHE_EXT: &str = "json";

/// La favicon di un workspace come la riceve il frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorkspaceFavicon {
    /// Impronta del contenuto: cambia solo se cambia l'immagine.
    pub revision: String,
    /// Tipo MIME, sempre un'immagine riconosciuta dai suoi byte.
    pub mime: String,
    /// Byte dell'immagine in base64.
    pub data: String,
    /// Percorso del file di origine, relativo alla radice del workspace.
    pub source: String,
}

impl WorkspaceFavicon {
    pub fn from_found(found: &Found) -> Self {
        Self {
            revision: revision_of(&found.bytes),
            mime: found.kind.mime().to_string(),
            data: STANDARD.encode(&found.bytes),
            source: found.source.clone(),
        }
    }

    /// Il contenuto e' ancora un'immagine coerente con il tipo e l'impronta dichiarati?
    /// Un file della cache modificato a mano non arriva al frontend.
    fn is_consistent(&self) -> bool {
        let Ok(bytes) = STANDARD.decode(&self.data) else { return false };
        bytes.len() as u64 <= MAX_ICON_BYTES
            && sniff(&bytes).is_some_and(|kind| kind.mime() == self.mime)
            && revision_of(&bytes) == self.revision
    }
}

/// Impronta esadecimale del contenuto.
fn revision_of(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Cartella delle favicon dentro `data_dir`.
pub fn favicons_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(FAVICONS_DIR)
}

/// File della favicon di `workspace_id`; errore per un id che non e' un nome di file sicuro.
fn cache_file(dir: &Path, workspace_id: &str) -> Result<PathBuf, String> {
    if !valid_workspace_id(workspace_id) {
        return Err(format!("id di workspace non valido: {}", crate::validate::clip(workspace_id)));
    }
    Ok(dir.join(format!("{workspace_id}.{CACHE_EXT}")))
}

/// La favicon salvata, se c'e' ed e' integra. Un file illeggibile si registra nel log e vale `None`.
pub fn load(dir: &Path, workspace_id: &str) -> Result<Option<WorkspaceFavicon>, String> {
    let path = cache_file(dir, workspace_id)?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    match serde_json::from_str::<WorkspaceFavicon>(&text) {
        Ok(favicon) if favicon.is_consistent() => Ok(Some(favicon)),
        Ok(_) | Err(_) => {
            log::warn!("favicon {workspace_id}: cache non valida in {}, ignorata", path.display());
            Ok(None)
        }
    }
}

/// Salva la favicon (scrittura atomica).
pub fn save(dir: &Path, workspace_id: &str, favicon: &WorkspaceFavicon) -> Result<(), String> {
    let path = cache_file(dir, workspace_id)?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let text = serde_json::to_string(favicon).map_err(|e| e.to_string())?;
    write_atomic(&path, &text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Cancella la favicon salvata; nessun file non e' un errore.
pub fn delete(dir: &Path, workspace_id: &str) -> Result<(), String> {
    let path = cache_file(dir, workspace_id)?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::favicon::image::ImageKind;
    use crate::files::TempDir;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    fn found(bytes: &[u8]) -> Found {
        Found { source: "public/favicon.png".into(), kind: ImageKind::Png, bytes: bytes.to_vec() }
    }

    #[test]
    fn a_saved_favicon_is_loaded_back_and_deleted() {
        let tmp = TempDir::new("favicon-cache");
        let dir = favicons_dir(tmp.path());
        let favicon = WorkspaceFavicon::from_found(&found(PNG));
        assert_eq!(load(&dir, "ws-1").unwrap(), None);
        save(&dir, "ws-1", &favicon).unwrap();
        assert!(dir.join("ws-1.json").is_file());
        assert_eq!(load(&dir, "ws-1").unwrap(), Some(favicon));
        delete(&dir, "ws-1").unwrap();
        assert_eq!(load(&dir, "ws-1").unwrap(), None);
        delete(&dir, "ws-1").unwrap();
    }

    #[test]
    fn the_revision_changes_only_with_the_content() {
        let a = WorkspaceFavicon::from_found(&found(PNG));
        let mut moved = found(PNG);
        moved.source = "favicon.png".into();
        assert_eq!(a.revision, WorkspaceFavicon::from_found(&moved).revision);
        let mut other = PNG.to_vec();
        other.push(1);
        assert_ne!(a.revision, WorkspaceFavicon::from_found(&found(&other)).revision);
        assert_eq!((a.mime.as_str(), a.revision.len()), ("image/png", 64));
    }

    #[test]
    fn a_corrupt_or_tampered_cache_is_ignored() {
        let tmp = TempDir::new("favicon-cache-bad");
        let dir = favicons_dir(tmp.path());
        tmp.write("favicons/a.json", b"{not json");
        assert_eq!(load(&dir, "a").unwrap(), None);
        let mut svg_as_png = WorkspaceFavicon::from_found(&found(PNG));
        svg_as_png.mime = "image/svg+xml".into();
        save(&dir, "b", &svg_as_png).unwrap();
        assert_eq!(load(&dir, "b").unwrap(), None);
        let mut html = WorkspaceFavicon::from_found(&found(PNG));
        html.data = STANDARD.encode(b"<html><script>alert(1)</script>");
        save(&dir, "c", &html).unwrap();
        assert_eq!(load(&dir, "c").unwrap(), None);
    }

    #[test]
    fn an_unsafe_workspace_id_never_becomes_a_path() {
        let dir = PathBuf::from("unused");
        for bad in ["", "../x", "a/b", "a\\b", "..", "c:x"] {
            assert!(load(&dir, bad).is_err(), "{bad}");
            assert!(delete(&dir, bad).is_err(), "{bad}");
            assert!(save(&dir, bad, &WorkspaceFavicon::from_found(&found(PNG))).is_err(), "{bad}");
        }
    }
}
