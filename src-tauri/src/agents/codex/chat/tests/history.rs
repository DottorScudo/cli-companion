use super::super::history::{
    candidate_of, history_from_turns, pick_thread, turns_from_list, turns_from_read, Candidate,
};
use super::{kinds, WORK_DIR};
use crate::chat::{ChatItem, NoticeLevel, ToolStatus, TurnOutcome};
use serde_json::{json, Value};

const TURNS: &str = include_str!("fixtures/history_turns.json");

fn fixture() -> Value {
    serde_json::from_str(TURNS).expect("JSON")
}

#[test]
fn the_most_recent_turns_come_back_oldest_first() {
    let turns = turns_from_list(&fixture());
    let first_messages: Vec<&str> =
        turns.iter().filter_map(|turn| turn["items"][0]["content"][0]["text"].as_str()).collect();
    // Il server li da' dal piu' recente (e' cio' che si chiede): la chat li rimette in ordine.
    assert_eq!(first_messages, ["RUNCMD echo ciao > out1.txt", "RUNCMD echo ciao > out2.txt"]);
    assert!(turns_from_list(&json!({})).is_empty());
}

#[test]
fn a_recorded_history_becomes_messages_commands_answers_and_turn_ends() {
    let history = history_from_turns(&turns_from_list(&fixture()), Some(WORK_DIR));
    assert_eq!(history.active_turn, None);
    assert_eq!(
        kinds(&history.items),
        ["user", "reasoning", "tool", "assistant", "turn-end", "user", "reasoning", "tool", "assistant", "turn-end"]
    );
    let statuses: Vec<ToolStatus> = history
        .items
        .iter()
        .filter_map(|item| match item {
            ChatItem::Tool { status, .. } => Some(*status),
            _ => None,
        })
        .collect();
    assert_eq!(statuses, [ToolStatus::Done, ToolStatus::Error]);
    assert!(history.items.iter().all(|item| match item {
        ChatItem::Assistant { streaming, .. } | ChatItem::Reasoning { streaming, .. } => !streaming,
        ChatItem::TurnEnd { outcome, usage, .. } => *outcome == TurnOutcome::Ok && usage.is_none(),
        _ => true,
    }));
}

#[test]
fn a_turn_in_progress_has_no_end_and_is_the_active_turn() {
    let turns = [
        json!({ "id": "t1", "status": "completed", "items": [] }),
        json!({ "id": "t2", "status": "inProgress", "items": [
            { "type": "userMessage", "id": "u", "content": [{ "type": "text", "text": "avanti" }] } ] }),
    ];
    let history = history_from_turns(&turns, None);
    assert_eq!(history.active_turn.as_deref(), Some("t2"));
    assert_eq!(kinds(&history.items), ["turn-end", "user"]);
}

#[test]
fn a_failed_turn_keeps_its_error_and_an_interrupted_one_says_so() {
    let turns = [
        json!({ "id": "t1", "status": "failed", "error": { "message": "rete assente" }, "items": [] }),
        json!({ "id": "t2", "status": "interrupted", "items": [] }),
    ];
    let items = history_from_turns(&turns, None).items;
    assert_eq!(kinds(&items), ["notice", "turn-end", "turn-end"]);
    assert!(matches!(&items[0], ChatItem::Notice { level: NoticeLevel::Error, text, .. } if text == "rete assente"));
    assert!(matches!(&items[1], ChatItem::TurnEnd { outcome: TurnOutcome::Failed, .. }));
    assert!(matches!(&items[2], ChatItem::TurnEnd { outcome: TurnOutcome::Interrupted, .. }));
}

#[test]
fn turns_without_an_id_or_with_unknown_items_are_tolerated() {
    let turns = [json!({ "items": [{ "type": "tipoNuovo", "id": "z" }] }), json!("rumore"), json!(null)];
    assert!(history_from_turns(&turns, None).items.is_empty());
    assert!(history_from_turns(&[], None).items.is_empty());
}

#[test]
fn the_read_reply_has_the_turns_already_in_order() {
    let reply = json!({ "thread": { "id": "t", "turns": [{ "id": "a" }, { "id": "b" }] } });
    let turns = turns_from_read(&reply);
    let ids: Vec<&str> = turns.iter().filter_map(|turn| turn["id"].as_str()).collect();
    assert_eq!(ids, ["a", "b"]);
    assert!(turns_from_read(&json!({})).is_empty());
}

#[test]
fn only_the_conversation_of_the_tab_is_a_candidate() {
    let main =
        json!({ "id": "t-main", "cwd": r"C:\work\proj", "updatedAt": 7, "parentThreadId": null, "ephemeral": false });
    assert_eq!(
        candidate_of(&main),
        Some(Candidate { id: "t-main".to_string(), cwd: Some(r"C:\work\proj".to_string()), updated_at: 7 })
    );
    assert!(candidate_of(&json!({ "id": "t-sub", "parentThreadId": "t-main" })).is_none(), "sotto-agente");
    assert!(candidate_of(&json!({ "id": "t-tmp", "ephemeral": true })).is_none(), "effimero");
    assert!(candidate_of(&json!({ "cwd": "x" })).is_none(), "senza id");
    assert!(candidate_of(&json!({ "id": "../strano" })).is_none(), "id non sicuro");
    assert_eq!(candidate_of(&json!({ "id": "t-bare" })).map(|c| (c.cwd, c.updated_at)), Some((None, 0)));
}

#[test]
fn the_requested_thread_wins_otherwise_the_most_recent() {
    let candidate = |id: &str, updated_at: i64| Candidate { id: id.to_string(), cwd: None, updated_at };
    let all = [candidate("a", 5), candidate("b", 9), candidate("c", 1)];
    assert_eq!(pick_thread(&all, None).map(|c| c.id.as_str()), Some("b"));
    assert_eq!(pick_thread(&all, Some("c")).map(|c| c.id.as_str()), Some("c"));
    // Una ripresa che il server non conosce: il piu' recente.
    assert_eq!(pick_thread(&all, Some("zzz")).map(|c| c.id.as_str()), Some("b"));
    assert!(pick_thread(&[], Some("a")).is_none());
}
