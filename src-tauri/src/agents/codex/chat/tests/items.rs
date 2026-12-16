use super::super::items::{chat_item, display_path, file_diffs, readable_command};
use crate::chat::{ChatItem, ChatOrigin, NoticeLevel, ToolStatus};
use serde_json::json;

#[test]
fn paths_are_shown_relative_to_the_working_folder_with_straight_slashes() {
    let cwd = Some(r"C:\work\proj");
    assert_eq!(display_path(r"C:\work\proj\src\a.rs", cwd), "src/a.rs");
    assert_eq!(display_path(r"c:\WORK\Proj\a.rs", cwd), "a.rs", "Windows non distingue le maiuscole");
    assert_eq!(display_path(r"C:\work\proj\a.rs", Some(r"C:\work\proj\")), "a.rs");
    // Un'altra cartella che inizia allo stesso modo, o fuori dalla cartella: assoluto.
    assert_eq!(display_path(r"C:\work\project\a.rs", cwd), "C:/work/project/a.rs");
    assert_eq!(display_path(r"D:\x\y", cwd), "D:/x/y");
    assert_eq!(display_path(r"C:\a\b", None), "C:/a/b");
    assert_eq!(display_path("src/a.rs", Some("")), "src/a.rs");
}

#[test]
fn a_command_is_read_from_its_recognised_actions_or_from_the_line() {
    let with_actions = json!({
        "command": "\"C:\\tools\\pwsh.exe\" -Command 'rg foo | head'",
        "commandActions": [{ "type": "search", "command": "rg foo" }, { "type": "unknown", "command": "head" }]
    });
    assert_eq!(readable_command(&with_actions).as_deref(), Some("rg foo ; head"));
    let plain = json!({ "command": "ls -la", "commandActions": [] });
    assert_eq!(readable_command(&plain).as_deref(), Some("ls -la"));
    assert_eq!(readable_command(&json!({})), None);
}

#[test]
fn a_user_message_keeps_its_text_and_marks_images_and_origin() {
    let item = json!({ "type": "userMessage", "id": "u1", "clientId": "cli-companion:7-1", "content": [
        { "type": "text", "text": "guarda" }, { "type": "localImage", "path": "C:/a.png" } ] });
    let ChatItem::User { id, text, origin, .. } = chat_item(&item, false, None).expect("messaggio") else { panic!() };
    assert_eq!((id.as_str(), text.as_str(), origin), ("user:u1", "guarda\n[immagine]", ChatOrigin::Chat));
    let typed =
        json!({ "type": "userMessage", "id": "u2", "clientId": null, "content": [{ "type": "text", "text": "x" }] });
    assert!(matches!(chat_item(&typed, false, None), Some(ChatItem::User { origin: ChatOrigin::Terminal, .. })));
    let empty = json!({ "type": "userMessage", "id": "u3", "content": [] });
    assert!(chat_item(&empty, false, None).is_none());
    assert!(chat_item(&json!({ "type": "userMessage", "id": "u4" }), false, None).is_none());
}

#[test]
fn messages_and_reasoning_appear_with_their_text_and_streaming_flag() {
    let message = json!({ "type": "agentMessage", "id": "m1", "text": "Ciao" });
    assert!(matches!(
        chat_item(&message, true, None),
        Some(ChatItem::Assistant { id, streaming: true, .. }) if id == "text:m1"
    ));
    assert!(matches!(chat_item(&message, false, None), Some(ChatItem::Assistant { streaming: false, .. })));
    assert!(chat_item(&json!({ "type": "agentMessage", "id": "m2", "text": "" }), true, None).is_none());
    let reasoning = json!({ "type": "reasoning", "id": "r1", "summary": ["Uno", "Due"], "content": ["grezzo"] });
    assert!(matches!(
        chat_item(&reasoning, false, None),
        Some(ChatItem::Reasoning { text, .. }) if text == "Uno\n\nDue"
    ));
    let raw_only = json!({ "type": "reasoning", "id": "r2", "summary": [], "content": ["grezzo"] });
    assert!(matches!(chat_item(&raw_only, false, None), Some(ChatItem::Reasoning { text, .. }) if text == "grezzo"));
    let empty = json!({ "type": "reasoning", "id": "r3", "summary": [], "content": [] });
    assert!(chat_item(&empty, false, None).is_none());
}

#[test]
fn a_command_that_exits_with_an_error_is_an_error_even_if_it_completed() {
    let item = |status: &str, exit: serde_json::Value| {
        json!({ "type": "commandExecution", "id": "c", "command": "x", "status": status, "exitCode": exit,
            "aggregatedOutput": "uscita", "commandActions": [] })
    };
    let status_of = |item| match chat_item(&item, false, None) {
        Some(ChatItem::Tool { status, .. }) => status,
        other => panic!("{other:?}"),
    };
    assert_eq!(status_of(item("inProgress", json!(null))), ToolStatus::Running);
    assert_eq!(status_of(item("completed", json!(0))), ToolStatus::Done);
    assert_eq!(status_of(item("completed", json!(2))), ToolStatus::Error);
    assert_eq!(status_of(item("failed", json!(null))), ToolStatus::Error);
    assert_eq!(status_of(item("declined", json!(null))), ToolStatus::Error);
}

#[test]
fn file_changes_become_diffs_for_adds_deletes_updates_and_moves() {
    let cwd = Some(r"C:\work\proj");
    let changes = json!([
        { "path": r"C:\work\proj\a.txt", "kind": { "type": "add" }, "diff": "uno\ndue\n" },
        { "path": r"C:\work\proj\b.txt", "kind": { "type": "delete" }, "diff": "vecchio\n" },
        { "path": r"C:\work\proj\c.txt", "kind": { "type": "update", "move_path": null }, "diff": "@@ -1 +1 @@\n-x\n+y" },
        { "path": r"C:\work\proj\d.txt", "kind": { "type": "update", "move_path": r"C:\work\proj\sub\e.txt" }, "diff": "@@ -1 +1 @@\n-p\n+q\n" },
        { "path": r"C:\work\proj\f.txt", "kind": { "type": "update" }, "diff": "--- a/f.txt\n+++ b/f.txt\n@@ -1 +1 @@\n-1\n+2\n" },
        { "kind": { "type": "add" }, "diff": "senza percorso" }
    ]);
    let diffs = file_diffs(Some(&changes), cwd);
    let shown: Vec<(&str, &str)> = diffs.iter().map(|diff| (diff.path.as_str(), diff.patch.as_str())).collect();
    assert_eq!(
        shown,
        [
            ("a.txt", "--- /dev/null\n+++ b/a.txt\n@@ -0,0 +1,2 @@\n+uno\n+due\n"),
            ("b.txt", "--- a/b.txt\n+++ /dev/null\n@@ -1,1 +0,0 @@\n-vecchio\n"),
            ("c.txt", "--- a/c.txt\n+++ b/c.txt\n@@ -1 +1 @@\n-x\n+y\n"),
            ("sub/e.txt", "--- a/d.txt\n+++ b/sub/e.txt\n@@ -1 +1 @@\n-p\n+q\n"),
            ("f.txt", "--- a/f.txt\n+++ b/f.txt\n@@ -1 +1 @@\n-1\n+2\n"),
        ]
    );
    assert!(file_diffs(None, cwd).is_empty());
    assert!(file_diffs(Some(&json!("non un elenco")), cwd).is_empty());
}

#[test]
fn a_file_change_names_its_files_and_a_declined_one_says_so() {
    let item = json!({ "type": "fileChange", "id": "f1", "status": "declined", "changes": [
        { "path": "a.txt", "kind": { "type": "add" }, "diff": "x\n" },
        { "path": "b.txt", "kind": { "type": "add" }, "diff": "y\n" } ] });
    let Some(ChatItem::Tool { name, title, input, status, output, diffs, .. }) = chat_item(&item, false, None) else {
        panic!()
    };
    assert_eq!(name, "apply_patch");
    assert_eq!(title.as_deref(), Some("a.txt (+1 file)"));
    assert_eq!(input, "a.txt\nb.txt");
    assert_eq!((status, output.as_deref(), diffs.len()), (ToolStatus::Error, Some("Rifiutato"), 2));
}

#[test]
fn mcp_tools_web_searches_and_the_rest_have_names_the_frontend_recognises() {
    let mcp = json!({ "type": "mcpToolCall", "id": "t1", "server": "cli-companion", "tool": "get_task",
        "arguments": { "description": "la prima attivita'" }, "status": "completed",
        "result": { "content": [{ "type": "text", "text": "fatto" }] }, "error": null });
    let Some(ChatItem::Tool { name, title, output, status, .. }) = chat_item(&mcp, false, None) else { panic!() };
    assert_eq!(name, "mcp__cli-companion__get_task");
    assert_eq!(
        (title.as_deref(), output.as_deref(), status),
        (Some("la prima attivita'"), Some("fatto"), ToolStatus::Done)
    );
    let failed = json!({ "type": "mcpToolCall", "id": "t2", "server": "s", "tool": "t", "arguments": null,
        "status": "failed", "error": { "message": "non raggiungibile" } });
    assert!(matches!(
        chat_item(&failed, false, None),
        Some(ChatItem::Tool { output: Some(text), status: ToolStatus::Error, .. }) if text == "non raggiungibile"
    ));
    let search = json!({ "type": "webSearch", "id": "w1", "query": "rust websocket" });
    assert!(
        matches!(chat_item(&search, true, None), Some(ChatItem::Tool { name, status: ToolStatus::Running, .. }) if name == "web_search")
    );
    assert!(matches!(chat_item(&search, false, None), Some(ChatItem::Tool { status: ToolStatus::Done, .. })));
    let dynamic = json!({ "type": "dynamicToolCall", "id": "d1", "tool": "mio", "arguments": { "a": 1 },
        "status": "completed", "success": false });
    assert!(
        matches!(chat_item(&dynamic, false, None), Some(ChatItem::Tool { name, status: ToolStatus::Error, .. }) if name == "mio")
    );
    let image = json!({ "type": "imageView", "id": "i1", "path": "C:/a.png" });
    assert!(matches!(chat_item(&image, false, None), Some(ChatItem::Tool { name, .. }) if name == "view_image"));
    let agent = json!({ "type": "collabAgentToolCall", "id": "a1", "prompt": "cerca", "status": "inProgress" });
    assert!(
        matches!(chat_item(&agent, true, None), Some(ChatItem::Tool { name, status: ToolStatus::Running, .. }) if name == "subagent")
    );
    let compaction = json!({ "type": "contextCompaction", "id": "k1" });
    assert!(matches!(chat_item(&compaction, false, None), Some(ChatItem::Notice { level: NoticeLevel::Info, .. })));
}

#[test]
fn unknown_or_malformed_items_are_not_elements() {
    for item in [
        json!({ "type": "tipoNuovo", "id": "z" }),
        json!({ "type": "userMessage" }),
        json!({ "id": "senza-tipo" }),
        json!("non un oggetto"),
        json!(null),
    ] {
        assert!(chat_item(&item, false, None).is_none(), "{item}");
    }
}
