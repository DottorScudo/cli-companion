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
