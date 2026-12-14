//! Tool del Progetto per le sessioni normali, presenti solo con il Progetto
//! acceso nel workspace del tab: `get_project`, `propose_project_changes` e il
//! campo `goal` dei task in `propose_tasks` e `update_task`. Con il Progetto
//! spento nulla di questo compare: elenco e schemi restano quelli di sempre.

use super::tool;
use crate::project::{ProjectOp, OPS_MAX, REASON_MAX, TITLE_MAX};
use serde_json::{json, Value};

/// La regola degli id (come gli id dei task): la usa il campo `goal` dei task.
const ID_PATTERN: &str = "^[a-z0-9][a-z0-9-]{0,39}$";

/// Frase delle istruzioni della sessione con il Progetto acceso.
pub(super) const PROJECT_INSTRUCTIONS: &str = " get_project reads this workspace's Project (roadmap, goals, \
    backlog, decisions) and propose_project_changes proposes changes the user approves in the app; set a task's \
    goal to link it to an open goal.";

/// I campi di ogni operazione e le regole, per il modello.
const OPS_DESCRIPTION: &str = "Applied in order; later ops may use ids created by earlier ones. Fields per op: \
    create_milestone{id,title,description?,target_date?} update_milestone{id,set{title?,description?,target_date?},replan?} \
    set_milestone_state{id,state:draft|frozen|done,replan?} reorder_roadmap{order:every milestone id} \
    remove_milestone{id,replan?} create_goal{id,title,description?,milestone?,replan?} \
    update_goal{id,set{title?,description?,milestone?,state:open|done|dropped},replan?} remove_goal{id,replan?} \
    create_backlog_item{id,kind:bug|feature|debt|idea,title,body?,goal?,state?:inbox|backlog|closed} \
    update_backlog_item{id,set{kind?,title?,body?,goal?,state?}} remove_backlog_item{id} \
    add_decision{id,title,context?,decision,alternatives?,goals?} supersede_decision{id,by}. You choose the ids \
    (a-z, 0-9, '-', max 40), unique per kind; dates are YYYY-MM-DD. In set, null clears target_date, milestone or \
    goal. The goals and target_date of a frozen milestone (and unfreezing it) change only with replan{reason}; \
    replan elsewhere is refused. A goal referenced by tasks, backlog items or decisions is not removed: set it \
    dropped. Decisions are never removed.";

/// Descrizione del campo `goal` di un task.
const GOAL_DESCRIPTION: &str = "Open Project goal the task works toward (get_project); null = none.";

/// `get_project` e `propose_project_changes`, in fondo ai tool della sessione.
pub(super) fn project_tools() -> [Value; 2] {
    [
        tool(
            "get_project",
            "Read this workspace's Project. Without id: a compact snapshot (roadmap with goals and linked-task \
             progress, open goals outside it, open backlog, latest decisions and events, pending proposals). With id: \
             the full milestone, goal, backlog item or decision with that id, with linked tasks and history.",
            json!({ "id": { "type": "string", "description": "Item id; omit for the snapshot." } }),
            &[],
        ),
        tool(
            "propose_project_changes",
            "Propose changes to this workspace's Project (read it first with get_project). The user approves or \
             discards the proposal in the app; nothing changes before the decision and you get NO feedback after \
             it: never wait. All-or-nothing validation, now and again on approval. Returns {proposal, status: \
             \"pending\"}.",
            json!({
                "reason": {
                    "type": "string",
                    "minLength": 1,
                    "maxLength": REASON_MAX,
                    "description": "Why, shown to the user."
                },
                "ops": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": OPS_MAX,
                    "items": op_schema(),
                    "description": OPS_DESCRIPTION
                },
                "replaces": {
                    "type": "string",
                    "description": "Id of a pending project proposal to replace (it keeps its place)."
                }
            }),
            &["reason", "ops"],
        ),
    ]
}

/// Lo schema di un'operazione: l'unione piatta dei campi di tutte (`op` dice
/// quali valgono). Volutamente leggero, lo legge il modello in ogni sessione:
/// forma e limiti li controlla il server con il tipo `ProjectOp` e `apply_ops`.
fn op_schema() -> Value {
    let text = json!({ "type": "string" });
    let reference = json!({ "type": ["string", "null"] });
    let ids = json!({ "type": "array", "items": text });
    json!({
        "type": "object",
        "properties": {
            "op": { "type": "string", "enum": ProjectOp::NAMES },
            "id": text,
            "title": { "type": "string", "maxLength": TITLE_MAX },
            "description": text,
            "target_date": reference,
            "state": text,
            "milestone": reference,
            "kind": text,
            "body": text,
            "goal": reference,
            "context": text,
            "decision": text,
            "alternatives": text,
            "goals": ids,
            "order": ids,
            "by": text,
            "set": { "type": "object" },
            "replan": { "type": "object", "properties": { "reason": text }, "required": ["reason"] }
        },
        "required": ["op"],
        "additionalProperties": false
    })
}

/// Il campo `goal` dei task in `propose_tasks` (ogni task proposto) e in
/// `update_task`: aggiunto solo con il Progetto acceso.
pub(super) fn add_goal_fields(tools: &mut [Value]) {
    let goal = json!({ "type": ["string", "null"], "pattern": ID_PATTERN, "description": GOAL_DESCRIPTION });
    for t in tools.iter_mut() {
        let props = match t["name"].as_str() {
            Some("propose_tasks") => &mut t["inputSchema"]["properties"]["tasks"]["items"]["properties"],
            Some("update_task") => &mut t["inputSchema"]["properties"],
            _ => continue,
        };
        props["goal"] = goal.clone();
    }
}
