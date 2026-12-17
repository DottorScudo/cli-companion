//! Contratto dei modelli: quelli che l'agente consiglia e la regola per
//! riconoscerne il nome.

use super::effort::EffortOption;
use crate::platform::Target;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Fascia di un modello: il core sceglie per fascia, non per nome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum ModelTier {
    /// Lavoro ben definito.
    Standard,
    /// Progettazione, modifiche rischiose, bug difficili.
    Strong,
}

/// Un modello consigliato dall'agente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SuggestedModel {
    /// Nome come lo vuole l'agente (quello passato al suo comando).
    pub id: &'static str,
    /// Nome mostrato all'utente.
    pub label: &'static str,
    pub tier: ModelTier,
}

/// Un modello che l'agente offre adesso, letto dall'agente stesso (comando o
/// file di cache), non scritto nel codice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ModelOption {
    /// Nome come lo vuole l'agente (quello passato al suo comando).
    pub id: String,
    /// Nome mostrato all'utente.
    pub label: String,
    pub description: Option<String>,
    /// Livelli di ragionamento che questo modello supporta; vuoto = quelli
    /// dell'agente (`EffortLevels::choices`).
    pub efforts: Vec<EffortOption>,
    /// Livello usato dal modello se non se ne sceglie uno (`id` di `efforts`).
    pub default_effort: Option<String>,
}

impl ModelOption {
    /// Un modello senza descrizione ne' livelli propri.
    pub fn plain(id: &str, label: &str) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            description: None,
            efforts: Vec::new(),
            default_effort: None,
        }
    }
}

impl From<&SuggestedModel> for ModelOption {
    fn from(model: &SuggestedModel) -> Self {
        Self::plain(model.id, model.label)
    }
}

/// Modelli di un agente.
pub trait ModelCatalog: Sync {
    /// Modelli consigliati, in ordine di preferenza dentro ogni fascia. Servono
    /// a scegliere per fascia (worker, bot): niente nomi di versione che
    /// invecchiano, vuoto se l'agente non ha un consiglio stabile.
    fn suggested(&self) -> &'static [SuggestedModel];

    /// Modelli che l'agente offre adesso nel `target`, letti dall'agente
    /// stesso (un suo comando o il suo file di cache). Vuoto = nessun elenco:
    /// si usa quello predefinito dell'agente. Puo' lanciare processi: fuori
    /// dal main thread; il core ne tiene il risultato per un'ora (`choices_of`).
    /// Per default sono i consigliati.
    fn available(&self, _target: &Target) -> Vec<ModelOption> {
        self.suggested().iter().map(ModelOption::from).collect()
    }

    /// Modello usato quando non se ne sceglie uno (`None` = decide l'agente).
    fn default_model(&self) -> Option<&'static str>;

    /// Regola dell'integrazione per un nome di modello. Deve rifiutare tutto
    /// cio' che non e' sicuro come singolo argomento di una riga di comando.
    fn is_valid(&self, model: &str) -> bool;
}
