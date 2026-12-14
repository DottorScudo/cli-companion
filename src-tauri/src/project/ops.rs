//! Le operazioni di una proposta di progetto, con le patch parziali. Solo tipi:
//! le applica (e le valida) `apply`. Gli id li sceglie chi propone, cosi' una
//! stessa proposta puo' creare un obiettivo e riferirlo nell'operazione dopo.

use super::model::{BacklogKind, BacklogState, GoalState, MilestoneState};
use crate::workspaces::de_double_option;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Ripianificazione esplicita: l'unico modo di cambiare perimetro o data di una
/// milestone congelata. Il motivo finisce nella storia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Replan {
    pub reason: String,
}

/// Campi da cambiare di una milestone; gli assenti restano. Lo stato cambia
/// solo con `set_milestone_state`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export)]
pub struct MilestonePatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// `null` = nessuna data.
    #[serde(deserialize_with = "de_double_option", skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional = nullable)]
    pub target_date: Option<Option<String>>,
}

/// Campi da cambiare di un obiettivo; gli assenti restano.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export)]
pub struct GoalPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// `null` = fuori da ogni milestone.
    #[serde(deserialize_with = "de_double_option", skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional = nullable)]
    pub milestone: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub state: Option<GoalState>,
}

/// Campi da cambiare di un elemento del backlog; gli assenti restano.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export)]
pub struct BacklogPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<BacklogKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub body: Option<String>,
    /// L'obiettivo in cui e' promosso; `null` = nessuno.
    #[serde(deserialize_with = "de_double_option", skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional = nullable)]
    pub goal: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub state: Option<BacklogState>,
}

/// Un'operazione sul progetto (`{"op": "create_goal", ...}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum ProjectOp {
    /// Nuova milestone, in fondo alla roadmap, in bozza.
    CreateMilestone {
        id: String,
        title: String,
        #[serde(default)]
        #[ts(optional, as = "Option<String>")]
        description: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        target_date: Option<String>,
    },
    UpdateMilestone {
        id: String,
        set: MilestonePatch,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        replan: Option<Replan>,
    },
    /// Congela (draft -> frozen), scongela (frozen -> draft, con `replan`) o
    /// chiude (draft o frozen -> done).
    SetMilestoneState {
        id: String,
        state: MilestoneState,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        replan: Option<Replan>,
    },
    /// Nuovo ordine della roadmap: ogni milestone una sola volta.
    ReorderRoadmap {
        order: Vec<String>,
    },
    RemoveMilestone {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        replan: Option<Replan>,
    },
    CreateGoal {
        id: String,
        title: String,
        #[serde(default)]
        #[ts(optional, as = "Option<String>")]
        description: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        milestone: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        replan: Option<Replan>,
    },
    UpdateGoal {
        id: String,
        set: GoalPatch,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        replan: Option<Replan>,
    },
    RemoveGoal {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        replan: Option<Replan>,
    },
    /// Nuovo elemento del backlog (in `inbox` se `state` manca).
    CreateBacklogItem {
        id: String,
        kind: BacklogKind,
        title: String,
        #[serde(default)]
        #[ts(optional, as = "Option<String>")]
        body: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        goal: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        state: Option<BacklogState>,
    },
    UpdateBacklogItem {
        id: String,
        set: BacklogPatch,
    },
    RemoveBacklogItem {
        id: String,
    },
    AddDecision {
        id: String,
        title: String,
        #[serde(default)]
        #[ts(optional, as = "Option<String>")]
        context: String,
        decision: String,
        #[serde(default)]
        #[ts(optional, as = "Option<String>")]
        alternatives: String,
        #[serde(default)]
        #[ts(optional, as = "Option<Vec<String>>")]
        goals: Vec<String>,
    },
    /// Marca la decisione `id` come sostituita da `by`, che deve essere in vigore.
    SupersedeDecision {
        id: String,
        by: String,
    },
}

impl ProjectOp {
    /// I nomi delle operazioni sul filo (`op`), nell'ordine del tipo: lo schema
    /// del tool `propose_project_changes` li elenca (un test li confronta con il tipo).
    pub const NAMES: [&'static str; 13] = [
        "create_milestone",
        "update_milestone",
        "set_milestone_state",
        "reorder_roadmap",
        "remove_milestone",
        "create_goal",
        "update_goal",
        "remove_goal",
        "create_backlog_item",
        "update_backlog_item",
        "remove_backlog_item",
        "add_decision",
        "supersede_decision",
    ];
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Un esemplare di ogni operazione: il `match` esaustivo obbliga ad
    /// aggiungere qui (e in `NAMES`) un'operazione nuova.
    fn sample(name: &str) -> ProjectOp {
        let op = serde_json::from_value(match name {
            "update_milestone" | "update_goal" | "update_backlog_item" => {
                json!({"op": name, "id": "a", "set": {"title": "T"}})
            }
            "set_milestone_state" => json!({"op": name, "id": "a", "state": "done"}),
            "reorder_roadmap" => json!({"op": name, "order": []}),
            "create_backlog_item" => json!({"op": name, "id": "a", "kind": "bug", "title": "T"}),
            "add_decision" => json!({"op": name, "id": "a", "title": "T", "decision": "D"}),
            "supersede_decision" => json!({"op": name, "id": "a", "by": "b"}),
            "create_milestone" | "create_goal" => json!({"op": name, "id": "a", "title": "T"}),
            _ => json!({"op": name, "id": "a"}),
        })
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        match op {
            ProjectOp::CreateMilestone { .. }
            | ProjectOp::UpdateMilestone { .. }
            | ProjectOp::SetMilestoneState { .. }
            | ProjectOp::ReorderRoadmap { .. }
            | ProjectOp::RemoveMilestone { .. }
            | ProjectOp::CreateGoal { .. }
            | ProjectOp::UpdateGoal { .. }
            | ProjectOp::RemoveGoal { .. }
            | ProjectOp::CreateBacklogItem { .. }
            | ProjectOp::UpdateBacklogItem { .. }
            | ProjectOp::RemoveBacklogItem { .. }
            | ProjectOp::AddDecision { .. }
            | ProjectOp::SupersedeDecision { .. } => op,
        }
    }

    #[test]
    fn the_names_are_exactly_the_wire_names_of_the_operations() {
        for name in ProjectOp::NAMES {
            assert_eq!(serde_json::to_value(sample(name)).unwrap()["op"], name);
        }
        let distinct: std::collections::HashSet<_> =
            ProjectOp::NAMES.iter().map(|n| std::mem::discriminant(&sample(n))).collect();
        assert_eq!(distinct.len(), ProjectOp::NAMES.len(), "every operation once");
        let unknown = serde_json::from_value::<ProjectOp>(json!({"op": "rename_goal", "id": "a"}));
        assert!(unknown.is_err());
    }
}
