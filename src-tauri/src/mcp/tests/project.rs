//! Il server MCP e il Progetto: i due tool e il campo `goal` dei task esistono
//! solo per una sessione con il Progetto acceso; spento, nulla cambia.

use super::*;

/// Solo il Progetto acceso.
const PROJECT: Gates = Gates { hub: false, project: true };
/// The session set with the Project on: the SESSION_TOOLS_CEILING set plus get_project, propose_project_changes (the
/// flat schema of the thirteen operations) and the `goal` field of the tasks (measured 14_726).
const SESSION_PROJECT_TOOLS_CEILING: usize = 14_800;
/// The session instructions with the Project on (measured 974).
const SESSION_PROJECT_INSTRUCTIONS_CEILING: usize = 1_000;

#[test]
fn size_budget_of_the_session_text_with_the_project_on() {
    let tools = serde_json::to_string(&tools_for(Role::Session, PROJECT)).unwrap().chars().count();
    assert!(
        tools <= SESSION_PROJECT_TOOLS_CEILING,
        "session tools with the Project are {tools} chars, ceiling {SESSION_PROJECT_TOOLS_CEILING}"
    );
    let instr = instructions(Some(Role::Session), Some("Proj (wsl, /home/u/app, shell: sh)"), PROJECT).chars().count();
    assert!(
        instr <= SESSION_PROJECT_INSTRUCTIONS_CEILING,
        "session instructions with the Project are {instr} chars, ceiling {SESSION_PROJECT_INSTRUCTIONS_CEILING}"
    );
}

/// Il campo `goal` dei task proposti e di `update_task`, se c'e'.
fn goal_fields(tools: &[Value]) -> (Option<&Value>, Option<&Value>) {
    let find = |name: &str| tools.iter().find(|t| t["name"] == name);
    let proposed =
        find("propose_tasks").and_then(|t| t["inputSchema"]["properties"]["tasks"]["items"]["properties"].get("goal"));
    let update = find("update_task").and_then(|t| t["inputSchema"]["properties"].get("goal"));
    (proposed, update)
}

#[test]
fn the_project_tools_and_the_goal_field_exist_only_for_a_session_with_the_project_on() {
    // Spento: elenco e schemi identici a quelli senza Progetto.
    assert_eq!(tools_for(Role::Session, NO_GATES), session_tools());
    assert_eq!(goal_fields(&session_tools()), (None, None));
    let off = list_for(&Fake::new("session"));
    assert_eq!(off, tool_names(&session_tools()));
    let on = list_for(&Fake::with_project("session"));
    assert_eq!(on[..off.len()], off[..]);
    assert_eq!(on[off.len()..], ["get_project", "propose_project_changes"]);
    let tools = tools_for(Role::Session, PROJECT);
    let (proposed, update) = goal_fields(&tools);
    for goal in [proposed.unwrap(), update.unwrap()] {
        assert_eq!(goal["type"], json!(["string", "null"]));
        assert_eq!(goal["pattern"], "^[a-z0-9][a-z0-9-]{0,39}$");
    }
    // Worker, revisore e pianificatore non li vedono mai.
    for role in [Role::Worker, Role::Reviewer, Role::Planner] {
        let every = Gates { hub: true, project: true };
        assert_eq!(tools_for(role, every), tools_for(role, HUB), "{}", role.as_str());
        assert_eq!(goal_fields(&tools_for(role, every)), (None, None), "{}", role.as_str());
    }
    for role in ["worker", "reviewer", "planner"] {
        assert!(!list_for(&Fake::with_project(role)).iter().any(|n| n.contains("project")), "{role}");
    }
}

#[test]
fn the_project_tools_are_unknown_with_the_project_off_and_forwarded_with_it() {
    let msg =
        json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_project","arguments":{"id":"g1"}}});
    let off = Fake::new("session");
    let r = send(&Server::default(), &off, msg.clone()).unwrap();
    assert_eq!(r["result"]["content"][0]["text"], "unknown tool, or not available for this session: get_project");
    assert!(off.calls().iter().all(|(m, _)| m == "whoami"));
    let on = Fake::with_project("session");
    let r = send(&Server::default(), &on, msg).unwrap();
    assert!(r["result"].get("isError").is_none());
    assert!(on.calls().contains(&("get_project".to_string(), json!({"id": "g1"}))));
    let server = Server::default();
    server.role(&Fake::with_project("session")).unwrap();
    assert_eq!(server.gates(), PROJECT);
}

#[test]
fn the_ops_schema_lists_every_operation_with_the_model_limits() {
    use crate::project::{ProjectOp, OPS_MAX, REASON_MAX, TITLE_MAX};
    let tools = tools_for(Role::Session, PROJECT);
    let propose = tools.iter().find(|t| t["name"] == "propose_project_changes").unwrap();
    let props = &propose["inputSchema"]["properties"];
    assert_eq!(keys(props), ["ops", "reason", "replaces"]);
    assert_eq!(propose["inputSchema"]["required"], json!(["reason", "ops"]));
    assert_eq!(
        (props["reason"]["maxLength"].as_u64(), props["ops"]["maxItems"].as_u64()),
        (Some(REASON_MAX as u64), Some(OPS_MAX as u64))
    );
    let op = &props["ops"]["items"];
    assert_eq!(op["properties"]["op"]["enum"], json!(ProjectOp::NAMES));
    assert_eq!(op["properties"]["title"]["maxLength"], TITLE_MAX);
    assert_eq!(op["required"], json!(["op"]));
    // Ogni campo che un'operazione puo' avere sta nello schema, e ogni nome compare nella descrizione.
    let description = props["ops"]["description"].as_str().unwrap();
    for name in ProjectOp::NAMES {
        assert!(description.contains(&format!("{name}{{")), "{name}");
    }
    let fields = [
        "id",
        "title",
        "description",
        "target_date",
        "state",
        "milestone",
        "kind",
        "body",
        "goal",
        "context",
        "decision",
        "alternatives",
        "goals",
        "order",
        "by",
        "set",
        "replan",
    ];
    let mut expected: Vec<&str> = fields.iter().copied().chain(["op"]).collect();
    expected.sort_unstable();
    assert_eq!(keys(&op["properties"]), expected);
    let get = tools.iter().find(|t| t["name"] == "get_project").unwrap();
    assert_eq!(keys(&get["inputSchema"]["properties"]), ["id"]);
    assert_eq!(get["inputSchema"]["required"], json!([]));
}

#[test]
fn the_session_instructions_mention_the_project_only_when_it_is_on() {
    let off = instructions(Some(Role::Session), Some("W"), NO_GATES);
    let on = instructions(Some(Role::Session), Some("W"), PROJECT);
    assert!(!off.contains("get_project") && on.contains("get_project") && on.contains("propose_project_changes"));
    // La stessa frase in piu', prima del workspace: il resto non cambia.
    let base = off.strip_suffix(" Your workspace: W.").unwrap();
    assert!(on.starts_with(base) && on.ends_with(" Your workspace: W."));
}
