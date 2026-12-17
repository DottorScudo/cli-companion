use super::super::history::items_from_messages;
use super::kinds;
use crate::chat::{ChatItem, ToolStatus};
use serde_json::{json, Value};

fn conversation() -> Value {
    // Dal piu' recente, come li elenca il server.
    json!([
        {
            "id": "msg_2", "role": "assistant", "time": { "created": 200 },
            "parts": [
                { "type": "step-start" },
                { "type": "reasoning", "id": "prt_1", "text": "Penso a come fare" },
                { "type": "tool", "id": "prt_2", "name": "write",
                  "state": { "status": "completed", "input": { "path": "a.txt", "content": "x" }, "output": "Scritto" } },
                { "type": "text", "id": "prt_3", "text": "Fatto" },
                { "type": "qualcosa-di-nuovo", "id": "prt_4", "data": [1, 2] }
            ]
        },
        { "id": "msg_1", "role": "user", "time": { "created": 100 }, "text": "Crea a.txt" }
    ])
}

#[test]
fn a_history_listed_from_the_most_recent_reads_from_the_oldest() {
    let items = items_from_messages(&conversation());
    assert_eq!(kinds(&items), ["user", "reasoning", "tool", "assistant"]);
    assert!(matches!(&items[0], ChatItem::User { text, .. } if text == "Crea a.txt"));
    assert!(matches!(&items[1], ChatItem::Reasoning { text, streaming: false, .. } if text == "Penso a come fare"));
    let ChatItem::Tool { id, name, status, output, diffs, .. } = &items[2] else { panic!("{items:?}") };
    assert_eq!((id.as_str(), name.as_str(), *status), ("tool:prt_2", "write", ToolStatus::Done));
    assert_eq!(output.as_deref(), Some("Scritto"));
    assert_eq!(diffs.len(), 1);
    assert!(matches!(&items[3], ChatItem::Assistant { text, .. } if text == "Fatto"));
}

#[test]
fn a_history_that_is_already_in_order_stays_in_order() {
    let mut list = conversation();
    list.as_array_mut().unwrap().reverse();
    assert_eq!(kinds(&items_from_messages(&list)), ["user", "reasoning", "tool", "assistant"]);
}

#[test]
fn the_list_can_be_wrapped_in_an_object() {
    for key in ["items", "messages", "data"] {
        let wrapped = json!({ key: conversation() });
        assert_eq!(items_from_messages(&wrapped).len(), 4, "{key}");
    }
}

#[test]
fn the_same_part_has_the_same_id_every_time() {
    let ids = |items: Vec<ChatItem>| items.iter().map(|item| item.id().to_string()).collect::<Vec<_>>();
    assert_eq!(ids(items_from_messages(&conversation())), ids(items_from_messages(&conversation())));
    assert!(ids(items_from_messages(&conversation())).contains(&"text:prt_3".to_string()));
}

#[test]
fn a_tool_that_failed_or_is_still_running_is_shown_as_such() {
    let list = json!([
        { "id": "m", "role": "assistant", "parts": [
            { "type": "tool", "id": "t1", "name": "bash",
              "state": { "status": "error", "input": { "command": "false" }, "error": "exit 1" } },
            { "type": "tool", "id": "t2", "name": "bash",
              "state": { "status": "running", "input": { "command": "sleep 9" } } }
        ] }
    ]);
    let items = items_from_messages(&list);
    assert!(matches!(&items[0], ChatItem::Tool { status: ToolStatus::Error, output: Some(o), .. } if o == "exit 1"));
    assert!(
        matches!(&items[1], ChatItem::Tool { status: ToolStatus::Running, output: None, title: Some(t), .. } if t == "sleep 9")
    );
}

#[test]
fn an_assistant_message_with_plain_text_content_is_one_answer() {
    let list = json!([{ "id": "m", "role": "assistant", "content": "ciao" }]);
    assert!(matches!(&items_from_messages(&list)[..], [ChatItem::Assistant { text, .. }] if text == "ciao"));
}

#[test]
fn what_is_not_a_conversation_is_empty() {
    for body in
        [json!(null), json!("x"), json!(42), json!({}), json!([]), json!([1, "a", null]), json!([{ "id": "m" }])]
    {
        assert!(items_from_messages(&body).is_empty(), "{body}");
    }
}
