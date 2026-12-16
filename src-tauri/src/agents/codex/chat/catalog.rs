//! I modelli di Codex come li elenca il server del tab (`model/list`): quelli
//! che l'account e il provider offrono adesso, ognuno con i suoi livelli di
//! ragionamento e i tipi di input che accetta. Il catalogo dell'integrazione
//! (`ModelCatalog::available`) parte da qui e ripiega sul file di cache di
//! Codex (`models.rs`) quando nessun server e' pronto.

use super::rpc::Rpc;
use super::server::{self, TabServer};
use super::wire::{initialize_params, str_of};
use crate::agents::{EffortOption, ModelOption};
use serde_json::{json, Value};
use std::time::Duration;

/// Attesa di ogni passo del dialogo con il server.
const LIST_TIMEOUT: Duration = if cfg!(test) { Duration::from_secs(2) } else { Duration::from_secs(8) };

/// Un modello come lo elenca il server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ListedModel {
    pub option: ModelOption,
    /// Il server non lo propone nel selettore.
    pub hidden: bool,
    pub is_default: bool,
    /// Accetta immagini come input (se il server non lo dice si assume di si').
    pub images: bool,
}

/// I modelli della risposta di `model/list`. Un elemento senza nome si salta.
pub(super) fn parse_model_list(reply: &Value) -> Vec<ListedModel> {
    let entries = reply.get("data").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    entries.iter().filter_map(listed).collect()
}

fn listed(model: &Value) -> Option<ListedModel> {
    let id = str_of(model, "model").or_else(|| str_of(model, "id"))?.to_string();
    let efforts: Vec<EffortOption> = model
        .get("supportedReasoningEfforts")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|effort| {
                    Some(EffortOption {
                        id: str_of(effort, "reasoningEffort")?.to_string(),
                        description: str_of(effort, "description").map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let images = model
        .get("inputModalities")
        .and_then(Value::as_array)
        .is_none_or(|list| list.iter().any(|modality| modality.as_str() == Some("image")));
    let flag = |key: &str| model.get(key).and_then(Value::as_bool).unwrap_or(false);
    Some(ListedModel {
        hidden: flag("hidden"),
        is_default: flag("isDefault"),
        images,
        option: ModelOption {
            label: str_of(model, "displayName").map_or_else(|| id.clone(), str::to_string),
            description: str_of(model, "description").map(str::to_string),
            default_effort: str_of(model, "defaultReasoningEffort").map(str::to_string),
            efforts,
            id,
        },
    })
}

/// I modelli da mostrare nel selettore: tutti tranne quelli nascosti.
pub(super) fn selectable(models: Vec<ListedModel>) -> Vec<ModelOption> {
    models.into_iter().filter(|model| !model.hidden).map(|model| model.option).collect()
}

/// I modelli letti da un server di tab gia' pronto (tutti i server dell'app
/// hanno lo stesso account), con una connessione breve. `None` se non c'e'
/// nessun server pronto o nessuno risponde: si usa la cache di Codex.
pub(in crate::agents::codex) fn server_models() -> Option<Vec<ModelOption>> {
    server::servers().into_iter().filter(|server| server.is_ready()).find_map(|server| models_of(&server))
}

fn models_of(server: &TabServer) -> Option<Vec<ModelOption>> {
    let (rpc, _incoming) = Rpc::connect(&server.endpoint(), None).ok()?;
    let models = list_models(&rpc);
    rpc.close();
    models.map(selectable).filter(|models| !models.is_empty())
}

fn list_models(rpc: &Rpc) -> Option<Vec<ListedModel>> {
    rpc.call("initialize", initialize_params(), LIST_TIMEOUT).ok()?;
    rpc.notify("initialized").ok()?;
    let reply = rpc.call("model/list", json!({}), LIST_TIMEOUT).ok()?;
    Some(parse_model_list(&reply))
}
