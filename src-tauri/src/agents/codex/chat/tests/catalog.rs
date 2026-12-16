use super::super::catalog::{parse_model_list, selectable, server_models};
use super::super::server::{self, Slot, TabServer};
use super::fake_server::FakeCodex;
use serde_json::{json, Value};
use std::sync::Arc;

const MODELS: &str = include_str!("fixtures/model_list.json");

fn fixture() -> Value {
    serde_json::from_str(MODELS).expect("JSON")
}

#[test]
fn the_server_list_becomes_models_with_their_own_levels_and_defaults() {
    let models = parse_model_list(&fixture());
    assert_eq!(models.len(), 5);
    let first = &models[0];
    assert_eq!((first.option.id.as_str(), first.option.label.as_str()), ("gpt-6.3-astra", "GPT-6.3-Astra"));
    assert_eq!(first.option.default_effort.as_deref(), Some("low"));
    let levels: Vec<&str> = first.option.efforts.iter().map(|effort| effort.id.as_str()).collect();
    assert_eq!(levels, ["low", "medium", "high", "xhigh", "max", "ultra", "persistent"]);
    assert_eq!(first.option.efforts[0].description.as_deref(), Some("Fast responses with lighter reasoning"));
    assert!(first.is_default && !first.hidden && first.images);
    assert!(!models[1].is_default);
}

#[test]
fn hidden_models_are_not_offered_and_text_only_models_take_no_images() {
    let models = parse_model_list(&fixture());
    let hidden = models.iter().find(|model| model.option.id == "hidden-model").expect("modello nascosto");
    assert!(hidden.hidden && !hidden.images);
    let offered = selectable(models);
    assert_eq!(offered.len(), 4);
    assert!(offered.iter().all(|model| model.id != "hidden-model"));
}

#[test]
fn a_sparse_entry_is_still_a_model_and_a_broken_reply_gives_none() {
    let sparse =
        parse_model_list(&json!({ "data": [{ "model": "x" }, { "id": "y" }, { "displayName": "senza nome" }, 5] }));
    let ids: Vec<&str> = sparse.iter().map(|model| model.option.id.as_str()).collect();
    assert_eq!(ids, ["x", "y"]);
    assert_eq!(sparse[0].option.label, "x");
    assert!(sparse[0].option.efforts.is_empty() && sparse[0].images && !sparse[0].hidden);
    assert!(parse_model_list(&json!({})).is_empty());
    assert!(parse_model_list(&Value::Null).is_empty());
}

#[test]
fn the_catalog_reads_the_models_of_a_ready_tab_server() {
    let list = fixture();
    let fake = FakeCodex::start("tok", move |message, peer| {
        if message["method"] == "model/list" {
            peer.reply(message, list.clone());
        }
    });
    let ready = TabServer::external(fake.endpoint());
    ready.wait_ready(std::time::Duration::from_secs(5)).expect("pronto");
    server::register("catalog-ready", Slot::Ready(Arc::clone(&ready)));
    let models = server_models().expect("modelli del server");
    assert_eq!(models.len(), 4);
    assert_eq!(models[0].id, "gpt-6.3-astra");
    assert_eq!(fake.requests_to("model/list").len(), 1);
    assert_eq!(fake.requests_to("initialize").len(), 1);
    server::remove("catalog-ready");
}
