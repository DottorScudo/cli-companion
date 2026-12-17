//! I percorsi degli allegati, sotto la radice `<app_data>/attachments/`:
//!
//! - `staging/<id>/<nome>`: caricato, non ancora inviato;
//! - `sessions/<sessione>/<id>/<nome>`: allegato a un messaggio della sessione.
//!
//! Una cartella per allegato: il nome resta quello ripulito (fino a 120
//! caratteri, sotto il limite di 255 di un componente) e si cancella o sposta
//! l'allegato intero con la sua cartella. Ogni componente si valida qui
//! (`valid_component` per id e sessione, `name::clean` per il nome): nessun
//! percorso puo' uscire dalla radice. Puro.

use super::{name, Attachment};
use std::path::{Path, PathBuf};

/// Nome della radice dentro la cartella dati dell'app.
pub const ROOT_DIR: &str = "attachments";
const STAGING_DIR: &str = "staging";
const SESSIONS_DIR: &str = "sessions";
/// Lunghezza massima di un id o di una sessione, in byte.
const COMPONENT_MAX: usize = 64;

pub const INVALID_ID: &str = "id dell'allegato non valido";
const INVALID_SESSION: &str = "sessione degli allegati non valida";

/// Un id o una sessione usabile come nome di cartella: 1..=64 lettere e cifre
/// ASCII, `-` e `_`, quindi nessun separatore ne' `..`.
pub fn valid_component(s: &str) -> bool {
    !s.is_empty() && s.len() <= COMPONENT_MAX && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// La radice degli allegati nella cartella dati dell'app.
pub fn root_in(data_dir: &Path) -> PathBuf {
    data_dir.join(ROOT_DIR)
}

pub fn staging_dir(root: &Path) -> PathBuf {
    root.join(STAGING_DIR)
}

/// La cartella di un allegato nello staging.
pub fn staged_dir(root: &Path, id: &str) -> Result<PathBuf, String> {
    Ok(staging_dir(root).join(checked(id, INVALID_ID)?))
}

/// La cartella che contiene quelle delle sessioni (mai lo staging).
pub fn sessions_root(root: &Path) -> PathBuf {
    root.join(SESSIONS_DIR)
}

/// La cartella degli allegati di una sessione.
pub fn session_dir(root: &Path, session: &str) -> Result<PathBuf, String> {
    Ok(sessions_root(root).join(checked(session, INVALID_SESSION)?))
}

/// La cartella di un allegato inviato nella sessione.
pub fn stored_dir(root: &Path, session: &str, id: &str) -> Result<PathBuf, String> {
    Ok(session_dir(root, session)?.join(checked(id, INVALID_ID)?))
}

/// Il file di un allegato inviato nella sessione. Il nome dei metadati deve
/// essere gia' ripulito: uno modificato a mano e' rifiutato.
pub fn stored_file(root: &Path, session: &str, attachment: &Attachment) -> Result<PathBuf, String> {
    if name::clean(&attachment.name).as_deref() != Ok(attachment.name.as_str()) {
        return Err("nome dell'allegato non valido".to_string());
    }
    Ok(stored_dir(root, session, &attachment.id)?.join(&attachment.name))
}

fn checked<'a>(component: &'a str, error: &str) -> Result<&'a str, String> {
    if valid_component(component) {
        Ok(component)
    } else {
        Err(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attachment(id: &str, name: &str) -> Attachment {
        Attachment { id: id.to_string(), name: name.to_string(), mime: "text/plain".to_string(), size: 1 }
    }

    #[test]
    fn paths_follow_the_documented_layout() {
        let root = root_in(Path::new("data"));
        assert_eq!(root, Path::new("data").join("attachments"));
        assert_eq!(staged_dir(&root, "att-1-2").unwrap(), root.join("staging").join("att-1-2"));
        let file = stored_file(&root, "tab-1", &attachment("att-1-2", "a b.txt")).unwrap();
        assert_eq!(file, root.join("sessions").join("tab-1").join("att-1-2").join("a b.txt"));
        assert_eq!(session_dir(&root, "tab-1").unwrap(), root.join("sessions").join("tab-1"));
        assert_eq!(sessions_root(&root), root.join("sessions"));
    }

    #[test]
    fn no_component_can_escape_the_root() {
        let root = Path::new("root");
        for bad in ["", ".", "..", "../x", "a/b", "a\\b", "C:", "a.b", "é", &"a".repeat(COMPONENT_MAX + 1)] {
            assert!(staged_dir(root, bad).is_err(), "{bad:?}");
            assert!(session_dir(root, bad).is_err(), "{bad:?}");
            assert!(stored_dir(root, "tab-1", bad).is_err(), "{bad:?}");
            assert!(stored_file(root, bad, &attachment("att-1", "x.txt")).is_err(), "{bad:?}");
        }
        for bad in ["..", "../x.txt", "a/b.txt", "a\\b.txt", "C:\\x.txt", "CON", "x.", ""] {
            assert!(stored_file(root, "tab-1", &attachment("att-1", bad)).is_err(), "{bad:?}");
        }
    }
}
