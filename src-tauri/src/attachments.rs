//! Gli allegati dei messaggi dell'utente a una sessione: salvataggio, elenco e
//! pulizia dei file. Modulo neutro: non sa chi li usa. L'unita' e' la
//! "sessione", una chiave opaca scelta dal chiamante (per esempio l'id del tab)
//! e validata come componente di un percorso. I file stanno in
//! `<app_data>/attachments/` (`layout`), mai nella repository dell'utente.
//!
//! Caricamento in due fasi: il chiamante mette il file nello staging (da un
//! percorso o dai byte) e riceve i metadati con l'id; all'invio del messaggio
//! `Claimed::take` sposta gli allegati nella cartella della sessione (se l'invio
//! fallisce `release` li riporta nello staging). Lo staging scaduto si toglie da
//! solo (`app::purge_staging_in_background` all'avvio, `app::prepare_staging` a
//! ogni caricamento); gli allegati di una sessione chiusa si tolgono con
//! `storage::forget_session`.
//!
//! Collegamento: per ora c'e' solo l'API Rust e la pulizia dello staging
//! all'avvio. I comandi Tauri (staging da percorso e da byte, lettura per
//! l'anteprima, percorso per aprire il file) arrivano con la chat unificata
//! della fase 4: per questo il modulo e' pubblico nella libreria e i suoi test
//! ne esercitano tutta l'API. Nato dagli allegati dell'Agents HUB (0.31).
//! Quando la chat aprira' gli allegati con l'app predefinita va aggiunto in
//! `capabilities/default.json` il permesso `opener:allow-open-path` sulla sola
//! cartella delle sessioni (`$APPDATA/attachments/sessions/**`): oggi non c'e',
//! perche' nessuno lo usa.
//!
//! Un file per responsabilita':
//! - `name`: pulizia dei nomi per Windows (puro);
//! - `mime`: il tipo dedotto da contenuto ed estensione (puro);
//! - `layout`: i percorsi, con la validazione di ogni componente (puro);
//! - `listing`: come gli allegati si raccontano agli agenti (puro);
//! - `storage`: le operazioni su disco (staging, spostamento, elenco, pulizia);
//! - `app`: la radice nella cartella dati dell'app e la pulizia all'avvio.

pub mod app;
pub mod layout;
pub mod listing;
mod mime;
mod name;
pub mod storage;

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};

/// Allegati di un messaggio.
pub const ATTACHMENTS_MAX: usize = 5;
/// Dimensione di un allegato, in byte (10 MB).
pub const ATTACHMENT_SIZE_MAX: u64 = 10 * 1024 * 1024;
/// Prefisso degli id degli allegati.
const ID_PREFIX: &str = "att";

/// Un file allegato. Il percorso non si salva: si ricava da radice, sessione,
/// `id` e `name` (`layout::stored_file`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    /// `att-<millisecondi>-<n>` (`next_id`).
    pub id: String,
    /// Il nome originale ripulito per Windows (`name::clean`).
    pub name: String,
    /// Dedotto da contenuto ed estensione; `application/octet-stream` se ignoto.
    pub mime: String,
    /// In byte.
    pub size: u64,
}

/// Contatore degli id: rende unici quelli dello stesso millisecondo.
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Nuovo id `att-<millisecondi>-<n>`: il contatore garantisce l'unicita' nello
/// stesso millisecondo, i millisecondi tra un avvio e l'altro. L'orologio lo
/// passa il chiamante.
pub fn next_id(now_ms: i64) -> String {
    let n = SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1;
    format!("{ID_PREFIX}-{now_ms}-{n}")
}

/// Gli id scelti dal chiamante per un messaggio: al massimo `ATTACHMENTS_MAX`,
/// senza doppioni, ognuno un componente di percorso sicuro.
pub fn validate_ids(ids: &[String]) -> Result<(), String> {
    if ids.len() > ATTACHMENTS_MAX {
        return Err(too_many());
    }
    let mut seen = HashSet::new();
    for id in ids {
        if !layout::valid_component(id) {
            return Err(layout::INVALID_ID.to_string());
        }
        if !seen.insert(id.as_str()) {
            return Err("lo stesso allegato è indicato due volte".to_string());
        }
    }
    Ok(())
}

/// I metadati degli allegati di un messaggio: limiti, id unici e validi, nomi
/// gia' ripuliti. Li costruisce l'app, ma un file modificato a mano non deve
/// poter indicare un percorso fuori dalla cartella degli allegati.
pub fn validate(list: &[Attachment]) -> Result<(), String> {
    let ids: Vec<String> = list.iter().map(|a| a.id.clone()).collect();
    validate_ids(&ids)?;
    for attachment in list {
        if attachment.size > ATTACHMENT_SIZE_MAX {
            return Err(too_large(&attachment.name));
        }
        if name::clean(&attachment.name).as_deref() != Ok(attachment.name.as_str()) {
            return Err("nome dell'allegato non valido".to_string());
        }
    }
    Ok(())
}

fn too_many() -> String {
    format!("un messaggio può avere al massimo {ATTACHMENTS_MAX} allegati")
}

fn too_large(name: &str) -> String {
    format!("«{name}» supera i {} MB consentiti per un allegato", ATTACHMENT_SIZE_MAX / (1024 * 1024))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attachment(id: &str, name: &str, size: u64) -> Attachment {
        Attachment { id: id.to_string(), name: name.to_string(), mime: "text/plain".to_string(), size }
    }

    #[test]
    fn ids_are_unique_and_valid_components() {
        let a = next_id(1_700_000_000_000);
        let b = next_id(1_700_000_000_000);
        assert_ne!(a, b);
        assert!(a.starts_with("att-1700000000000-"), "{a}");
        assert!(validate_ids(&[a, b]).is_ok());
    }

    #[test]
    fn ids_are_bounded_unique_and_safe() {
        let ids = |n: usize| (0..n).map(|i| format!("att-1-{i}")).collect::<Vec<_>>();
        assert!(validate_ids(&[]).is_ok() && validate_ids(&ids(ATTACHMENTS_MAX)).is_ok());
        assert!(validate_ids(&ids(ATTACHMENTS_MAX + 1)).unwrap_err().contains("5"));
        assert!(validate_ids(&["att-1-1".to_string(), "att-1-1".to_string()]).unwrap_err().contains("due volte"));
        for bad in ["", "..", "../x", "a/b", "a\\b", "a.b"] {
            assert!(validate_ids(&[bad.to_string()]).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn metadata_must_respect_the_limits_and_carry_clean_names() {
        assert!(validate(&[attachment("att-1-1", "nota.txt", ATTACHMENT_SIZE_MAX)]).is_ok());
        assert!(validate(&[attachment("att-1-1", "nota.txt", ATTACHMENT_SIZE_MAX + 1)]).unwrap_err().contains("10 MB"));
        for bad in ["../x.txt", "a/b.txt", "CON.txt", "x.", ""] {
            assert!(validate(&[attachment("att-1-1", bad, 1)]).is_err(), "{bad:?}");
        }
    }
}
