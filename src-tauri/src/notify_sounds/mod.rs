//! Suoni di notifica personalizzati dell'app (impostazione globale): il ding di
//! fine lavoro e il richiamo "serve una risposta" si possono sostituire,
//! ciascuno per conto suo, con un WAV PCM di al massimo 8 secondi.
//!
//! - I file stanno in `<data_dir>/sounds/<ding|attention>.wav` (scrittura atomica).
//! - Quale suono e' personalizzato, e quanto dura, sta in `notify_sounds.json`
//!   (busta versionata di `store`).
//! - Un file mancante o non valido vale come predefinito: il frontend suona la
//!   sequenza sintetizzata (`src/lib/notifySound.ts`).
//!
//! La validazione dei byte e' in `wav` (pura); qui le operazioni su una cartella
//! dati qualsiasi (testabili con una cartella temporanea), in `commands` i
//! comandi Tauri.

pub mod commands;
mod wav;

use crate::store::{adopt_envelope, data_dir, write_atomic, JsonFile, JsonStore};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::Manager;
use ts_rs::TS;

/// Sottocartella della cartella dati con i file dei suoni.
const SOUNDS_DIR: &str = "sounds";

/// Quale dei due suoni dell'app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum NotifySoundKind {
    /// Fine lavoro.
    Ding,
    /// Serve una risposta.
    Attention,
}

impl NotifySoundKind {
    /// Nome del file nella cartella dei suoni.
    fn file_name(self) -> &'static str {
        match self {
            Self::Ding => "ding.wav",
            Self::Attention => "attention.wav",
        }
    }

    /// Il valore come arriva dal frontend (header di `notify_sound_set`).
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "ding" => Ok(Self::Ding),
            "attention" => Ok(Self::Attention),
            _ => Err("suono di notifica sconosciuto".to_string()),
        }
    }
}

/// Un suono personalizzato salvato.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CustomSound {
    /// Durata in millisecondi, letta dall'intestazione del WAV.
    pub duration_ms: u32,
}

/// I suoni dell'app: `None` = quello predefinito (sintetizzato).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NotifySounds {
    #[serde(default)]
    pub ding: Option<CustomSound>,
    #[serde(default)]
    pub attention: Option<CustomSound>,
}

impl NotifySounds {
    fn slot(&mut self, kind: NotifySoundKind) -> &mut Option<CustomSound> {
        match kind {
            NotifySoundKind::Ding => &mut self.ding,
            NotifySoundKind::Attention => &mut self.attention,
        }
    }

    fn get(&self, kind: NotifySoundKind) -> Option<CustomSound> {
        match kind {
            NotifySoundKind::Ding => self.ding,
            NotifySoundKind::Attention => self.attention,
        }
    }
}

static SETTINGS_FILE: JsonFile<NotifySounds> = JsonFile::new("notify_sounds.json", &[adopt_envelope]);

pub type NotifySoundsStore = JsonStore<NotifySounds>;

pub fn new_store() -> NotifySoundsStore {
    JsonStore::new(&SETTINGS_FILE)
}

pub fn load_from_disk(app: &tauri::App) {
    match data_dir(app.handle()) {
        Ok(dir) => app.state::<NotifySoundsStore>().load(&dir),
        Err(e) => log::error!("cartella dati non disponibile, suoni di notifica non caricati: {e}"),
    }
}

fn sound_path(dir: &Path, kind: NotifySoundKind) -> PathBuf {
    dir.join(SOUNDS_DIR).join(kind.file_name())
}

/// I suoni personalizzati utilizzabili: quelli dichiarati il cui file c'e' ed
/// e' valido. Un file mancante o rovinato vale come predefinito (con un avviso
/// nel log), senza toccare le impostazioni. Bloccante.
pub fn effective(dir: &Path, store: &NotifySoundsStore) -> NotifySounds {
    let mut sounds = store.get();
    for kind in [NotifySoundKind::Ding, NotifySoundKind::Attention] {
        if sounds.get(kind).is_some() {
            if let Err(e) = read(dir, store, kind) {
                log::warn!("suono di notifica {kind:?} non utilizzabile, si usa il predefinito: {e}");
                *sounds.slot(kind) = None;
            }
        }
    }
    sounds
}

/// Valida `bytes` e li salva come suono `kind`; un file non valido non tocca
/// il suono precedente. Il file si scrive dentro `update`, che serializza le
/// modifiche (senza bloccare i lettori): file e impostazioni restano allineati.
/// Bloccante.
pub fn save(
    dir: &Path,
    store: &NotifySoundsStore,
    kind: NotifySoundKind,
    bytes: &[u8],
) -> Result<NotifySounds, String> {
    let info = wav::validate(bytes)?;
    let path = sound_path(dir, kind);
    store.update(dir, |s| {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("cartella dei suoni: {e}"))?;
        }
        write_atomic(&path, bytes).map_err(|e| format!("salvataggio del suono: {e}"))?;
        *s.slot(kind) = Some(CustomSound { duration_ms: info.duration_ms });
        Ok(())
    })?;
    Ok(effective(dir, store))
}

/// Torna al suono predefinito e cancella il file (gia' assente va bene); se la
/// cancellazione fallisce il suono resta quello personalizzato. Bloccante.
pub fn reset(dir: &Path, store: &NotifySoundsStore, kind: NotifySoundKind) -> Result<NotifySounds, String> {
    store.update(dir, |s| {
        match std::fs::remove_file(sound_path(dir, kind)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cancellazione del suono: {e}")),
        }
        *s.slot(kind) = None;
        Ok(())
    })?;
    Ok(effective(dir, store))
}

/// I byte del suono personalizzato `kind`, ricontrollati: errore se e' quello
/// predefinito o se il file manca o non e' valido. Bloccante.
pub fn read(dir: &Path, store: &NotifySoundsStore, kind: NotifySoundKind) -> Result<Vec<u8>, String> {
    if store.get().get(kind).is_none() {
        return Err("il suono non è personalizzato".to_string());
    }
    let path = sound_path(dir, kind);
    let len = std::fs::metadata(&path).map_err(|e| format!("lettura del suono: {e}"))?.len();
    if len > wav::MAX_BYTES as u64 {
        return Err("il file del suono è troppo grande".to_string());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("lettura del suono: {e}"))?;
    wav::validate(&bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::wav::tests::wav;
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cc-sounds-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const HALF_SECOND: CustomSound = CustomSound { duration_ms: 500 };

    #[test]
    fn defaults_have_no_custom_sound() {
        assert_eq!(new_store().get(), NotifySounds::default());
        let parsed: NotifySounds = serde_json::from_str("{}").unwrap();
        assert_eq!(parsed, NotifySounds::default());
        assert_eq!(NotifySoundKind::parse("ding").unwrap(), NotifySoundKind::Ding);
        assert_eq!(NotifySoundKind::parse("attention").unwrap(), NotifySoundKind::Attention);
        assert!(NotifySoundKind::parse("../ding").is_err());
    }

    #[test]
    fn save_writes_the_file_and_survives_a_reload() {
        let dir = temp_dir("save");
        let store = new_store();
        let bytes = wav(8_000, 4_000);
        let sounds = save(&dir, &store, NotifySoundKind::Attention, &bytes).unwrap();
        assert_eq!(sounds, NotifySounds { ding: None, attention: Some(HALF_SECOND) });
        assert_eq!(std::fs::read(dir.join("sounds").join("attention.wav")).unwrap(), bytes);
        let reloaded = new_store();
        reloaded.load(&dir);
        assert_eq!(effective(&dir, &reloaded), sounds);
        assert_eq!(read(&dir, &reloaded, NotifySoundKind::Attention).unwrap(), bytes);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_two_sounds_are_independent() {
        let dir = temp_dir("independent");
        let store = new_store();
        save(&dir, &store, NotifySoundKind::Ding, &wav(8_000, 4_000)).unwrap();
        let both = save(&dir, &store, NotifySoundKind::Attention, &wav(8_000, 8_000)).unwrap();
        assert_eq!(both.ding, Some(HALF_SECOND));
        assert_eq!(both.attention, Some(CustomSound { duration_ms: 1000 }));
        let after = reset(&dir, &store, NotifySoundKind::Ding).unwrap();
        assert_eq!(after, NotifySounds { ding: None, attention: Some(CustomSound { duration_ms: 1000 }) });
        assert!(dir.join("sounds").join("attention.wav").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_invalid_file_keeps_the_previous_sound() {
        let dir = temp_dir("invalid");
        let store = new_store();
        let good = wav(8_000, 4_000);
        save(&dir, &store, NotifySoundKind::Ding, &good).unwrap();
        for bad in [b"ID3 non e' un wav".to_vec(), wav(8_000, 8_000 * 9)] {
            assert!(save(&dir, &store, NotifySoundKind::Ding, &bad).is_err());
        }
        assert_eq!(store.get().ding, Some(HALF_SECOND));
        assert_eq!(std::fs::read(dir.join("sounds").join("ding.wav")).unwrap(), good);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reset_deletes_the_file_and_tolerates_a_missing_one() {
        let dir = temp_dir("reset");
        let store = new_store();
        save(&dir, &store, NotifySoundKind::Ding, &wav(8_000, 4_000)).unwrap();
        assert_eq!(reset(&dir, &store, NotifySoundKind::Ding).unwrap(), NotifySounds::default());
        assert!(!dir.join("sounds").join("ding.wav").exists());
        assert!(read(&dir, &store, NotifySoundKind::Ding).is_err());
        assert_eq!(reset(&dir, &store, NotifySoundKind::Ding).unwrap(), NotifySounds::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_or_corrupt_files_fall_back_to_the_default() {
        let dir = temp_dir("fallback");
        let store = new_store();
        save(&dir, &store, NotifySoundKind::Ding, &wav(8_000, 4_000)).unwrap();
        save(&dir, &store, NotifySoundKind::Attention, &wav(8_000, 4_000)).unwrap();
        std::fs::remove_file(dir.join("sounds").join("ding.wav")).unwrap();
        std::fs::write(dir.join("sounds").join("attention.wav"), b"RIFF rovinato").unwrap();
        assert_eq!(effective(&dir, &store), NotifySounds::default());
        assert!(read(&dir, &store, NotifySoundKind::Ding).is_err());
        assert!(read(&dir, &store, NotifySoundKind::Attention).is_err());
        // Le impostazioni non cambiano: un nuovo salvataggio ripristina il suono.
        assert_eq!(store.get().ding, Some(HALF_SECOND));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_default_sound_has_no_bytes_to_read() {
        let dir = temp_dir("default-read");
        let store = new_store();
        std::fs::create_dir_all(dir.join("sounds")).unwrap();
        std::fs::write(dir.join("sounds").join("ding.wav"), wav(8_000, 10)).unwrap();
        assert!(read(&dir, &store, NotifySoundKind::Ding).unwrap_err().contains("non è personalizzato"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
