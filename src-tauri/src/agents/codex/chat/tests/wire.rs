use super::super::wire::{
    approval_result, card_options, image_input, initialize_params, is_safe_id, mode_policy, offered_decisions,
    request_key, str_of, text_input, thread_of, ApprovalKind,
};
use crate::agents::PermissionMode;
use crate::chat::PermissionDecision;
use serde_json::json;

#[test]
fn the_handshake_opts_in_to_settings_and_out_of_the_noise() {
    let params = initialize_params();
    assert_eq!(params["clientInfo"]["name"], "cli_companion");
    assert_eq!(params["capabilities"]["experimentalApi"], true);
    let opted_out: Vec<&str> = params["capabilities"]["optOutNotificationMethods"]
        .as_array()
        .expect("elenco")
        .iter()
        .filter_map(|m| m.as_str())
        .collect();
    assert!(opted_out.contains(&"account/rateLimits/updated") && opted_out.contains(&"remoteControl/status/changed"));
    // Cio' che la chat legge non si disattiva.
    for needed in ["thread/tokenUsage/updated", "item/started", "item/completed", "serverRequest/resolved", "error"] {
        assert!(!opted_out.contains(&needed), "{needed}");
    }
}

#[test]
fn inputs_have_the_shape_the_server_expects() {
    assert_eq!(text_input("ciao"), json!({ "type": "text", "text": "ciao", "text_elements": [] }));
    assert_eq!(image_input("C:/a.png"), json!({ "type": "localImage", "path": "C:/a.png" }));
}

#[test]
fn small_accessors_ignore_what_is_missing_or_empty() {
    let value = json!({ "threadId": "t1", "empty": "", "number": 3 });
    assert_eq!(str_of(&value, "threadId"), Some("t1"));
    assert_eq!((str_of(&value, "empty"), str_of(&value, "number"), str_of(&value, "manca")), (None, None, None));
    assert_eq!(thread_of(&value), Some("t1"));
    assert_eq!(thread_of(&json!({})), None);
    assert_eq!((request_key(&json!(7)), request_key(&json!("abc"))), ("7".to_string(), "abc".to_string()));
    assert!(is_safe_id("019abc-def_1.x") && !is_safe_id("") && !is_safe_id("a/b") && !is_safe_id("a b"));
    assert!(!is_safe_id(&"a".repeat(129)));
}

#[test]
fn the_card_offers_what_the_server_offers_and_always_a_way_to_say_no() {
    use PermissionDecision::{Always, Once, Reject};
    let strings = |list: &[&str]| list.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    assert_eq!(card_options(ApprovalKind::Command, Some(&strings(&["accept", "cancel"]))), [Once, Reject]);
    assert_eq!(
        card_options(ApprovalKind::Command, Some(&strings(&["accept", "acceptForSession"]))),
        [Once, Always, Reject]
    );
    // Un elenco senza `accept`: non si puo' consentire una volta sola.
    assert_eq!(card_options(ApprovalKind::Command, Some(&strings(&["cancel"]))), [Reject]);
    // Senza elenco: un comando offre solo il permesso una tantum, una modifica ai file anche quello di sessione.
    assert_eq!(card_options(ApprovalKind::Command, None), [Once, Reject]);
    assert_eq!(card_options(ApprovalKind::FileChange, None), [Once, Always, Reject]);
}

#[test]
fn only_the_plain_decisions_are_read_from_the_server_list() {
    let params = json!({ "availableDecisions": ["accept", { "acceptWithExecpolicyAmendment": { "execpolicy_amendment": ["x"] } }, "cancel"] });
    assert_eq!(offered_decisions(&params), Some(vec!["accept".to_string(), "cancel".to_string()]));
    assert_eq!(offered_decisions(&json!({})), None);
    assert_eq!(offered_decisions(&json!({ "availableDecisions": "accept" })), None);
}

#[test]
fn each_answer_maps_to_one_server_decision_and_never_to_a_persistent_rule() {
    assert_eq!(approval_result(PermissionDecision::Once), json!({ "decision": "accept" }));
    assert_eq!(approval_result(PermissionDecision::Always), json!({ "decision": "acceptForSession" }));
    assert_eq!(approval_result(PermissionDecision::Reject), json!({ "decision": "decline" }));
}

#[test]
fn modes_map_to_the_same_policies_as_the_workers_and_bypass_is_not_live() {
    assert_eq!(mode_policy(PermissionMode::Plan), Some(("never", json!({ "type": "readOnly" }))));
    assert_eq!(mode_policy(PermissionMode::Default), Some(("on-request", json!({ "type": "readOnly" }))));
    assert_eq!(mode_policy(PermissionMode::AcceptEdits), Some(("on-request", json!({ "type": "workspaceWrite" }))));
    assert_eq!(mode_policy(PermissionMode::Bypass), None);
}
