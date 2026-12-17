//! Modelli e livelli di ragionamento che un agente offre adesso. Li legge
//! l'agente stesso (`ModelCatalog::available`, `EffortLevels::choices`): qui
//! si tengono in memoria per un'ora, per agente e ambiente, e si tolgono i nomi
//! che non sono sicuri come argomento di una riga di comando.

use super::contracts::{AgentIntegration, EffortOption, ModelOption};
use crate::platform::Target;
use crate::ttl_cache::TtlCache;
use std::sync::OnceLock;
use std::time::Duration;

/// Per quanto si tiene un elenco letto con successo: si rilegge alla prima
/// richiesta dopo l'ora (l'apertura di una chat).
const CHOICES_TTL: Duration = Duration::from_secs(60 * 60);
/// Oltre questi modelli l'elenco non e' piu' utilizzabile in un menu.
const MAX_MODELS: usize = 300;
const EFFORT_MAX: usize = 24;

/// Cio' che un agente offre nel composer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgentChoices {
    pub models: Vec<ModelOption>,
    /// Livelli dell'agente, per i modelli che non ne dichiarano di propri.
    pub efforts: Vec<EffortOption>,
}

impl AgentChoices {
    fn is_empty(&self) -> bool {
        self.models.is_empty() && self.efforts.is_empty()
    }
}

fn cache() -> &'static TtlCache<(String, String), AgentChoices> {
    static C: OnceLock<TtlCache<(String, String), AgentChoices>> = OnceLock::new();
    C.get_or_init(|| TtlCache::new(CHOICES_TTL))
}

/// Un livello e' una parola corta: finisce in un'etichetta e in un confronto, mai in una shell.
fn valid_effort(id: &str) -> bool {
    !id.is_empty() && id.len() <= EFFORT_MAX && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

fn clean_efforts(efforts: Vec<EffortOption>) -> Vec<EffortOption> {
    let mut clean: Vec<EffortOption> = Vec::new();
    for effort in efforts.into_iter().filter(|e| valid_effort(&e.id)) {
        if !clean.iter().any(|seen| seen.id == effort.id) {
            clean.push(effort);
        }
    }
    clean
}

/// Letto dall'agente, senza cache: solo modelli validi per l'agente, senza
/// doppioni, e livelli ammessi.
fn read(integration: &dyn AgentIntegration, target: &Target) -> AgentChoices {
    let caps = integration.capabilities();
    let mut models: Vec<ModelOption> = Vec::new();
    if let Some(catalog) = caps.models {
        for mut model in catalog.available(target) {
            if !catalog.is_valid(&model.id) || models.iter().any(|seen| seen.id == model.id) {
                continue;
            }
            if model.label.trim().is_empty() {
                model.label = model.id.clone();
            }
            model.efforts = clean_efforts(model.efforts);
            model.default_effort = model.default_effort.take().filter(|d| model.efforts.iter().any(|e| &e.id == d));
            models.push(model);
            if models.len() == MAX_MODELS {
                break;
            }
        }
    }
    let efforts = caps.effort.map(|e| clean_efforts(e.choices(target))).unwrap_or_default();
    AgentChoices { models, efforts }
}

/// Modelli e livelli dell'agente nel `target`. Bloccante la prima volta (puo'
/// lanciare il comando dell'agente): da chiamare fuori dal main thread. Una
/// lettura vuota non si ricorda, cosi' un agente installato dopo si vede subito.
pub fn choices_of(integration: &dyn AgentIntegration, target: &Target) -> AgentChoices {
    let key = (integration.id().to_string(), target.key());
    if let Some(known) = cache().get(&key) {
        return known;
    }
    let read = read(integration, target);
    if !read.is_empty() {
        cache().put(key, read.clone());
    }
    read
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::testing::{FakeIntegration, FAKE_EFFORT_LEVELS, FAKE_MODEL_LARGE, FAKE_MODEL_SMALL};

    #[test]
    fn an_agent_with_the_default_contracts_offers_its_suggestions_and_levels() {
        let fake = FakeIntegration::full("fake-choices");
        let got = read(&fake, &Target::Windows);
        let ids: Vec<_> = got.models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, [FAKE_MODEL_SMALL, FAKE_MODEL_LARGE]);
        let efforts: Vec<_> = got.efforts.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(efforts, FAKE_EFFORT_LEVELS.map(|e| e.as_str()));
    }

    #[test]
    fn an_agent_without_contracts_offers_nothing() {
        let bare = FakeIntegration::bare("fake-bare-choices", "fake");
        assert_eq!(read(&bare, &Target::Windows), AgentChoices::default());
    }

    #[test]
    fn efforts_keep_only_short_words_once() {
        let raw = ["low", "low", "x high", "", "ultra", "a;b", "off"].map(EffortOption::plain).to_vec();
        let ids: Vec<_> = clean_efforts(raw).into_iter().map(|e| e.id).collect();
        assert_eq!(ids, ["low", "ultra", "off"]);
    }

    #[test]
    fn a_read_is_kept_for_the_next_request() {
        let fake = FakeIntegration::full("fake-choices-cache");
        let first = choices_of(&fake, &Target::Windows);
        assert!(!first.models.is_empty());
        let other = Target::Wsl { distro: "Distro".to_string() };
        assert_eq!(cache().get(&("fake-choices-cache".to_string(), Target::Windows.key())), Some(first));
        assert_eq!(cache().get(&("fake-choices-cache".to_string(), other.key())), None);
    }
}
