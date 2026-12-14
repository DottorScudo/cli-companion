//! Operazioni sulle decisioni: si aggiungono e, al massimo, si marcano come
//! sostituite da un'altra decisione in vigore. Non si modificano ne' si rimuovono.

use super::super::fields::{self, TEXT_MAX};
use super::super::history::Events;
use super::super::model::{Project, ProjectDecision, ProjectEntity, ProjectEventKind, ProjectRef};
use super::{duplicate, limit_reached, DECISIONS_MAX, DECISION_GOALS_MAX};
use crate::validate::{ErrorCode, ValidationError};

pub(super) struct NewDecision<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub context: &'a str,
    pub decision: &'a str,
    pub alternatives: &'a str,
    pub goals: &'a [String],
}

pub(super) fn add(p: &mut Project, ev: &mut Events, new: NewDecision) -> Result<(), ValidationError> {
    fields::check_id(new.id)?;
    if p.decisions.iter().any(|d| d.id == new.id) {
        return Err(duplicate(new.id));
    }
    if p.decisions.len() >= DECISIONS_MAX {
        return Err(limit_reached("decisions", DECISIONS_MAX));
    }
    if new.goals.len() > DECISION_GOALS_MAX {
        return Err(ValidationError::new(ErrorCode::ProjectDecisionGoalsTooMany).max(DECISION_GOALS_MAX));
    }
    let mut goals: Vec<String> = Vec::with_capacity(new.goals.len());
    for goal in new.goals {
        p.goal_position(goal)?;
        if !goals.contains(goal) {
            goals.push(goal.clone());
        }
    }
    let decision = ProjectDecision {
        id: new.id.to_string(),
        title: fields::title(new.title)?,
        context: fields::optional("context", new.context, TEXT_MAX)?,
        decision: fields::required("decision", new.decision, TEXT_MAX)?,
        alternatives: fields::optional("alternatives", new.alternatives, TEXT_MAX)?,
        goals,
        decided_at: ev.at(),
        superseded_by: None,
    };
    ev.on(ProjectEventKind::DecisionAdded, ProjectEntity::Decision, &decision.id, &decision.title);
    p.decisions.push(decision);
    Ok(())
}

/// `by` deve essere in vigore: cosi' le sostituzioni non formano cicli.
pub(super) fn supersede(p: &mut Project, ev: &mut Events, id: &str, by: &str) -> Result<(), ValidationError> {
    if id == by {
        return Err(ValidationError::new(ErrorCode::ProjectDecisionSelf).value(id));
    }
    let index = p.decision_position(id)?;
    let replacement = p.decision_position(by)?;
    for checked in [index, replacement] {
        if p.decisions[checked].superseded_by.is_some() {
            return Err(ValidationError::new(ErrorCode::ProjectDecisionSuperseded).value(&p.decisions[checked].id));
        }
    }
    let decision = &mut p.decisions[index];
    decision.superseded_by = Some(by.to_string());
    let refs = vec![ProjectRef::new(ProjectEntity::Decision, id), ProjectRef::new(ProjectEntity::Decision, by)];
    ev.push(ProjectEventKind::DecisionSuperseded, &decision.title, refs);
    Ok(())
}
