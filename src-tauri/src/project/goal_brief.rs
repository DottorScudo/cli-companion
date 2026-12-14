//! Il contesto dell'obiettivo per il worker di un task collegato (blocco `goal`
//! di `get_task`): cosa si vuole ottenere, in quale milestone e le decisioni in
//! vigore che lo riguardano. Lo legge un modello: chiavi in inglese. Puro.

use super::model::{Milestone, Project, ProjectDecision};
use crate::validate::clip_with_ellipsis;
use serde::Serialize;

/// Decisioni nel contesto: le piu' recenti.
pub const BRIEF_DECISIONS: usize = 20;
/// Caratteri del testo di una decisione nel contesto.
pub const BRIEF_DECISION_MAX: usize = 2_000;

#[derive(Debug, Serialize)]
pub struct GoalBrief<'a> {
    id: &'a str,
    title: &'a str,
    description: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    milestone: Option<MilestoneBrief<'a>>,
    /// Le decisioni collegate all'obiettivo e non sostituite, dalla meno recente.
    decisions: Vec<DecisionBrief<'a>>,
}

#[derive(Debug, Serialize)]
struct MilestoneBrief<'a> {
    title: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_date: Option<&'a str>,
}

impl<'a> MilestoneBrief<'a> {
    fn of(milestone: &'a Milestone) -> Self {
        Self { title: &milestone.title, target_date: milestone.target_date.as_deref() }
    }
}

#[derive(Debug, Serialize)]
struct DecisionBrief<'a> {
    title: &'a str,
    decision: String,
}

impl<'a> DecisionBrief<'a> {
    fn of(decision: &'a ProjectDecision) -> Self {
        Self { title: &decision.title, decision: clip_with_ellipsis(&decision.decision, BRIEF_DECISION_MAX) }
    }
}

impl Project {
    /// Il contesto dell'obiettivo `id`; `None` se non esiste (rimosso nel frattempo).
    pub fn goal_brief(&self, id: &str) -> Option<GoalBrief<'_>> {
        let goal = self.goals.iter().find(|g| g.id == id)?;
        let milestone = goal.milestone.as_deref().and_then(|m| self.milestones.iter().find(|x| x.id == m));
        let in_force: Vec<&ProjectDecision> =
            self.decisions.iter().filter(|d| d.superseded_by.is_none() && d.goals.iter().any(|g| g == id)).collect();
        let recent = &in_force[in_force.len().saturating_sub(BRIEF_DECISIONS)..];
        Some(GoalBrief {
            id: &goal.id,
            title: &goal.title,
            description: &goal.description,
            milestone: milestone.map(MilestoneBrief::of),
            decisions: recent.iter().map(|d| DecisionBrief::of(d)).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::apply::apply_ops;
    use crate::project::links::TaskLinks;
    use crate::project::model::ProjectAuthor;
    use crate::project::ops::ProjectOp;
    use serde_json::{json, Value};

    fn project_with(ops: Value) -> Project {
        let ops: Vec<ProjectOp> = serde_json::from_value(ops).unwrap();
        apply_ops(&Project::default(), &ops, &ProjectAuthor::Pm, &TaskLinks::default(), 1).unwrap().project
    }

    fn brief(project: &Project, id: &str) -> Value {
        serde_json::to_value(project.goal_brief(id)).unwrap()
    }

    #[test]
    fn the_brief_carries_goal_milestone_and_the_decisions_in_force() {
        let project = project_with(json!([
            {"op": "create_milestone", "id": "beta", "title": "Beta", "target_date": "2027-03-31"},
            {"op": "create_goal", "id": "login", "title": "Login", "description": "OAuth e sessioni", "milestone": "beta"},
            {"op": "create_goal", "id": "docs", "title": "Docs"},
            {"op": "add_decision", "id": "d1", "title": "Token", "decision": "JWT", "goals": ["login"]},
            {"op": "add_decision", "id": "d2", "title": "Token v2", "decision": "Sessioni opache", "goals": ["login"]},
            {"op": "supersede_decision", "id": "d1", "by": "d2"},
            {"op": "add_decision", "id": "d3", "title": "Altro", "decision": "Markdown", "goals": ["docs"]}
        ]));
        assert_eq!(
            brief(&project, "login"),
            json!({
                "id": "login", "title": "Login", "description": "OAuth e sessioni",
                "milestone": {"title": "Beta", "target_date": "2027-03-31"},
                "decisions": [{"title": "Token v2", "decision": "Sessioni opache"}]
            })
        );
        assert_eq!(
            brief(&project, "docs"),
            json!({"id": "docs", "title": "Docs", "description": "", "decisions": [{"title": "Altro", "decision": "Markdown"}]})
        );
        assert_eq!(brief(&project, "nope"), Value::Null);
    }

    #[test]
    fn the_brief_keeps_the_latest_decisions_and_clips_long_ones() {
        let mut ops = vec![json!({"op": "create_goal", "id": "g", "title": "G"})];
        ops.extend((0..BRIEF_DECISIONS + 2).map(|i| {
            json!({"op": "add_decision", "id": format!("d{i}"), "title": format!("D{i}"),
                   "decision": "x".repeat(BRIEF_DECISION_MAX + 10), "goals": ["g"]})
        }));
        let project = project_with(Value::Array(ops));
        let v = brief(&project, "g");
        let decisions = v["decisions"].as_array().unwrap();
        assert_eq!(decisions.len(), BRIEF_DECISIONS);
        let (first, last) = (decisions[0]["title"].as_str(), decisions.last().unwrap()["title"].as_str());
        assert_eq!((first, last), (Some("D2"), Some(format!("D{}", BRIEF_DECISIONS + 1).as_str())));
        assert_eq!(decisions[0]["decision"].as_str().unwrap().chars().count(), BRIEF_DECISION_MAX + 1);
    }
}
