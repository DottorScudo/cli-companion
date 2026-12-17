//! Lo stato condiviso delle ricerche: quali workspace sono stati cercati da poco e la
//! generazione della cache di ciascuno, che impedisce a una ricerca partita prima di
//! una rimozione o di un cambio di cartella di riscrivere la favicon vecchia. Poi la
//! decisione (pura) su cosa fare della cache dopo una ricerca.

use super::cache::WorkspaceFavicon;
use super::search::Found;
use crate::ttl_cache::TtlCache;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

/// Entro questo tempo da una ricerca, una nuova risponde con la cache: cambiare
/// progetto avanti e indietro non lancia un `wsl.exe` a ogni clic.
const RECHECK_AFTER: Duration = Duration::from_secs(15);

pub struct FaviconState {
    recent: TtlCache<String, ()>,
    /// Generazione della cache per workspace. Il lock protegge anche le operazioni sul
    /// file della cache (una scrittura locale di pochi KB), mai la ricerca.
    generations: Mutex<HashMap<String, u64>>,
}

impl Default for FaviconState {
    fn default() -> Self {
        Self { recent: TtlCache::new(RECHECK_AFTER), generations: Mutex::new(HashMap::new()) }
    }
}

impl FaviconState {
    pub fn recently_checked(&self, workspace_id: &str) -> bool {
        self.recent.get(&workspace_id.to_string()).is_some()
    }

    /// Generazione attuale: da leggere prima di cominciare una ricerca.
    pub fn generation(&self, workspace_id: &str) -> u64 {
        self.lock().get(workspace_id).copied().unwrap_or_default()
    }

    /// Esegue `write` e segna il workspace come cercato, se nel frattempo la cache non e'
    /// stata invalidata (`generation` e' ancora quella attuale); altrimenti `None`.
    pub fn commit<T>(&self, workspace_id: &str, generation: u64, write: impl FnOnce() -> T) -> Option<T> {
        let generations = self.lock();
        if generations.get(workspace_id).copied().unwrap_or_default() != generation {
            return None;
        }
        self.recent.put(workspace_id.to_string(), ());
        Some(write())
    }

    /// Invalida la cache del workspace (rimosso o spostato) ed esegue `delete`: le ricerche
    /// gia' partite non la riscrivono e la prossima ricerca non aspetta `RECHECK_AFTER`.
    pub fn invalidate<T>(&self, workspace_id: &str, delete: impl FnOnce() -> T) -> T {
        let mut generations = self.lock();
        *generations.entry(workspace_id.to_string()).or_default() += 1;
        self.recent.remove(&workspace_id.to_string());
        delete()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, u64>> {
        // Un panic durante una scrittura non lascia la mappa incoerente: si continua.
        self.generations.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Cosa fare della cache dopo una ricerca riuscita.
#[derive(Debug, PartialEq, Eq)]
pub enum Update {
    Unchanged,
    Save(WorkspaceFavicon),
    Remove,
}

/// La favicon trovata sostituisce quella salvata se l'immagine o il file di origine
/// sono cambiati; nessuna favicon trovata toglie quella salvata (il file e' sparito).
pub fn update_for(cached: Option<&WorkspaceFavicon>, found: Option<&Found>) -> Update {
    match (cached, found) {
        (None, None) => Update::Unchanged,
        (Some(_), None) => Update::Remove,
        (cached, Some(found)) => {
            let fresh = WorkspaceFavicon::from_found(found);
            let same = cached.is_some_and(|c| c.revision == fresh.revision && c.source == fresh.source);
            if same {
                Update::Unchanged
            } else {
                Update::Save(fresh)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::favicon::image::ImageKind;

    fn found(source: &str, bytes: &[u8]) -> Found {
        Found { source: source.into(), kind: ImageKind::Png, bytes: bytes.to_vec() }
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    #[test]
    fn the_cache_changes_only_when_the_image_or_its_origin_change() {
        let a = found("favicon.png", PNG);
        let saved = WorkspaceFavicon::from_found(&a);
        assert_eq!(update_for(None, None), Update::Unchanged);
        assert_eq!(update_for(Some(&saved), None), Update::Remove);
        assert_eq!(update_for(None, Some(&a)), Update::Save(saved.clone()));
        assert_eq!(update_for(Some(&saved), Some(&a)), Update::Unchanged);
        let moved = found("public/favicon.png", PNG);
        assert_eq!(update_for(Some(&saved), Some(&moved)), Update::Save(WorkspaceFavicon::from_found(&moved)));
        let mut edited = PNG.to_vec();
        edited.push(0);
        let edited = found("favicon.png", &edited);
        assert_eq!(update_for(Some(&saved), Some(&edited)), Update::Save(WorkspaceFavicon::from_found(&edited)));
    }

    #[test]
    fn a_search_started_before_an_invalidation_does_not_write() {
        let state = FaviconState::default();
        let before = state.generation("w");
        assert_eq!(state.invalidate("w", || "deleted"), "deleted");
        assert_eq!(state.commit("w", before, || "written"), None);
        assert!(!state.recently_checked("w"));
        let after = state.generation("w");
        assert_eq!(state.commit("w", after, || "written"), Some("written"));
        assert!(state.recently_checked("w"));
    }

    #[test]
    fn an_invalidation_forgets_the_recent_search() {
        let state = FaviconState::default();
        state.commit("w", state.generation("w"), || ());
        assert!(state.recently_checked("w") && !state.recently_checked("other"));
        state.invalidate("w", || ());
        assert!(!state.recently_checked("w"));
    }
}
