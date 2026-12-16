//! Modelli e livelli di ragionamento di Codex, letti dalla cache che la CLI
//! tiene nella sua cartella (`<CODEX_HOME>/models_cache.json`, `~/.codex` se la
//! variabile manca): Codex la aggiorna da solo con il catalogo dell'account,
//! quindi qui non c'e' nessun nome di modello.
//!
//! ```json
//! { "models": [ { "slug", "display_name", "description", "priority", "visibility",
//!                 "default_reasoning_level",
//!                 "supported_reasoning_levels": [ { "effort", "description" } ] } ] }
//! ```

use super::package::home;
use crate::agents::{EffortOption, ModelOption};
use crate::platform::Target;
use serde_json::Value;

/// Nome del file nella cartella di Codex.
const CACHE_FILE: &str = "models_cache.json";
/// Una cache piu' grande non e' un elenco di modelli.
const MAX_BYTES: u64 = 8 * 1024 * 1024;
/// Valore di `visibility` dei modelli che la CLI non propone nel suo selettore.
const HIDDEN: &str = "hide";

fn text(value: &Value, key: &str) -> Option<String> {
    value[key].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// I modelli della cache nell'ordine di `priority` (a parita', quello del
/// file), senza quelli nascosti. Un testo non valido o senza `models` e' un elenco vuoto.
fn parse_models(json: &str) -> Vec<ModelOption> {
    let Ok(root) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    let Some(entries) = root["models"].as_array() else { return Vec::new() };
    let mut listed: Vec<&Value> =
        entries.iter().filter(|m| m["visibility"].as_str() != Some(HIDDEN) && text(m, "slug").is_some()).collect();
    listed.sort_by_key(|m| m["priority"].as_i64().unwrap_or(i64::MAX));
    listed
        .into_iter()
        .filter_map(|m| {
            let id = text(m, "slug")?;
            let efforts: Vec<EffortOption> = m["supported_reasoning_levels"]
                .as_array()
                .map(|levels| {
                    levels
                        .iter()
                        .filter_map(|l| {
                            Some(EffortOption { id: text(l, "effort")?, description: text(l, "description") })
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(ModelOption {
                label: text(m, "display_name").unwrap_or_else(|| id.clone()),
                description: text(m, "description"),
                default_effort: text(m, "default_reasoning_level"),
                efforts,
                id,
            })
        })
        .collect()
}

/// L'elenco dei modelli di Codex nel `target`; vuoto se la cache non c'e' o non si legge.
pub(super) fn read_models(target: &Target) -> Vec<ModelOption> {
    let Ok(path) = home(target).map(|dir| dir.join(CACHE_FILE)) else { return Vec::new() };
    if std::fs::metadata(&path).map_or(true, |meta| meta.len() > MAX_BYTES) {
        return Vec::new();
    }
    std::fs::read_to_string(path).map(|json| parse_models(&json)).unwrap_or_default()
}

/// I modelli che Codex offre adesso: quelli del server di un tab con la chat
/// (l'elenco dell'account e del provider, con i livelli di ogni modello), se ce
/// n'e' uno pronto; altrimenti quelli della cache. Il server gira solo su Windows.
pub(super) fn current_models(target: &Target) -> Vec<ModelOption> {
    if matches!(target, Target::Windows) {
        if let Some(models) = super::chat::server_models() {
            return models;
        }
    }
    read_models(target)
}

/// I livelli di tutti i modelli, ciascuno una volta, nell'ordine in cui compaiono.
pub(super) fn union_of_efforts(models: &[ModelOption]) -> Vec<EffortOption> {
    let mut union: Vec<EffortOption> = Vec::new();
    for effort in models.iter().flat_map(|m| &m.efforts) {
        if !union.iter().any(|seen| seen.id == effort.id) {
            union.push(EffortOption { description: None, ..effort.clone() });
        }
    }
    union
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Forma verificata della cache: l'ordine e' quello di `priority`.
    const CACHE: &str = r#"{
        "fetched_at": "2026-01-01T00:00:00Z",
        "models": [
            { "slug": "m-b", "display_name": "Model B", "description": "Il secondo", "priority": 2,
              "visibility": "list", "default_reasoning_level": "low",
              "supported_reasoning_levels": [
                  { "effort": "low", "description": "Veloce" }, { "effort": "high", "description": "" } ] },
            { "slug": "m-hidden", "priority": 0, "visibility": "hide",
              "supported_reasoning_levels": [ { "effort": "low" } ] },
            { "slug": "m-a", "display_name": "Model A", "priority": 1, "default_reasoning_level": "medium",
              "supported_reasoning_levels": [ { "effort": "medium" }, { "effort": "high" }, { "effort": "max" } ] },
            { "slug": "m-bare" },
            { "display_name": "senza slug" }
        ]
    }"#;

    fn ids(models: &[ModelOption]) -> Vec<&str> {
        models.iter().map(|m| m.id.as_str()).collect()
    }

    #[test]
    fn lists_visible_models_by_priority_with_their_own_levels() {
        let models = parse_models(CACHE);
        assert_eq!(ids(&models), ["m-a", "m-b", "m-bare"]);
        let a = &models[0];
        assert_eq!((a.label.as_str(), a.default_effort.as_deref()), ("Model A", Some("medium")));
        let levels: Vec<_> = a.efforts.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(levels, ["medium", "high", "max"]);
    }

    #[test]
    fn keeps_descriptions_and_drops_the_empty_ones() {
        let models = parse_models(CACHE);
        let b = &models[1];
        assert_eq!(b.description.as_deref(), Some("Il secondo"));
        assert_eq!(b.efforts[0].description.as_deref(), Some("Veloce"));
        assert_eq!(b.efforts[1].description, None);
    }

    #[test]
    fn a_model_without_details_uses_its_slug_and_has_no_levels() {
        let bare = &parse_models(CACHE)[2];
        assert_eq!(
            (bare.label.as_str(), bare.description.as_deref(), bare.default_effort.as_deref()),
            ("m-bare", None, None)
        );
        assert!(bare.efforts.is_empty());
    }

    #[test]
    fn a_broken_or_foreign_cache_gives_no_models() {
        for json in ["", "not json", "[]", "{}", r#"{"models": {}}"#, r#"{"models": []}"#] {
            assert!(parse_models(json).is_empty(), "{json:?}");
        }
    }

    #[test]
    fn the_levels_of_the_agent_are_the_union_in_order_of_appearance() {
        let union = union_of_efforts(&parse_models(CACHE));
        let levels: Vec<_> = union.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(levels, ["medium", "high", "max", "low"]);
        assert!(union.iter().all(|e| e.description.is_none()));
        assert!(union_of_efforts(&[]).is_empty());
    }
}
