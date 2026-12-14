//! Il dettaglio completo di un elemento per id (`get_project` con `id`). Gli id
//! sono unici per tipo, quindi uno stesso id puo' nominare piu' elementi (una
//! milestone e un obiettivo `auth`): il dettaglio li riporta tutti, ciascuno
//! sotto il suo tipo.

use super::{last, BacklogRow, DecisionRow, EventRow, GoalRow, SNAPSHOT_EVENTS};
use crate::project::links::{LinkedTask, Progress, TaskLinks};
use crate::project::model::{
    BacklogItem, Milestone, Project, ProjectDecision, ProjectEntity, ProjectEvent, ProjectGoal,
};
use crate::validate::{ErrorCode, ValidationError};
use serde::Serialize;

/// Gli elementi con l'id chiesto, uno per tipo.
#[derive(Debug, Serialize)]
pub struct Detail<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    milestone: Option<MilestoneDetail<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    goal: Option<GoalDetail<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    backlog_item: Option<ItemDetail<'a, BacklogItem>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    decision: Option<ItemDetail<'a, ProjectDecision>>,
}

#[derive(Debug, Serialize)]
struct MilestoneDetail<'a> {
    #[serde(flatten)]
    milestone: &'a Milestone,
    /// Posizione nella roadmap, da 1.
    position: usize,
    tasks: Progress,
    goals: Vec<GoalRow<'a>>,
    /// I task collegati ai suoi obiettivi, nell'ordine degli obiettivi.
    linked_tasks: Vec<&'a LinkedTask>,
    history: Vec<EventRow<'a>>,
}

#[derive(Debug, Serialize)]
struct GoalDetail<'a> {
    #[serde(flatten)]
    goal: &'a ProjectGoal,
    tasks: Progress,
    linked_tasks: &'a [LinkedTask],
    /// Elementi del backlog promossi nell'obiettivo.
    backlog: Vec<BacklogRow<'a>>,
    /// Decisioni collegate all'obiettivo.
    decisions: Vec<DecisionRow<'a>>,
    history: Vec<EventRow<'a>>,
}

/// Un elemento senza collegamenti da calcolare: i suoi campi e la sua storia.
#[derive(Debug, Serialize)]
struct ItemDetail<'a, T> {
    #[serde(flatten)]
    item: &'a T,
    history: Vec<EventRow<'a>>,
}

/// Il dettaglio di ogni elemento con id `id`; errore se nessuno lo ha.
pub fn detail<'a>(project: &'a Project, id: &str, links: &'a TaskLinks) -> Result<Detail<'a>, ValidationError> {
    let found = Detail {
        milestone: project.milestones.iter().position(|m| m.id == id).map(|i| milestone(project, i, links)),
        goal: project.goals.iter().find(|g| g.id == id).map(|g| goal(project, g, links)),
        backlog_item: project
            .backlog
            .iter()
            .find(|b| b.id == id)
            .map(|item| ItemDetail { item, history: history(project, ProjectEntity::Backlog, id) }),
        decision: project
            .decisions
            .iter()
            .find(|d| d.id == id)
            .map(|item| ItemDetail { item, history: history(project, ProjectEntity::Decision, id) }),
    };
    let nothing = found.milestone.is_none() && found.goal.is_none();
    if nothing && found.backlog_item.is_none() && found.decision.is_none() {
        return Err(ValidationError::new(ErrorCode::ProjectItemNotFound).value(id));
    }
    Ok(found)
}

fn milestone<'a>(project: &'a Project, index: usize, links: &'a TaskLinks) -> MilestoneDetail<'a> {
    let milestone = &project.milestones[index];
    let goals: Vec<&ProjectGoal> =
        project.goals.iter().filter(|g| g.milestone.as_deref() == Some(milestone.id.as_str())).collect();
    MilestoneDetail {
        milestone,
        position: index + 1,
        tasks: links.progress(goals.iter().map(|g| g.id.as_str())),
        linked_tasks: goals.iter().flat_map(|g| links.of_goal(&g.id)).collect(),
        goals: goals.into_iter().map(|g| GoalRow::of(g, links)).collect(),
        history: history(project, ProjectEntity::Milestone, &milestone.id),
    }
}

fn goal<'a>(project: &'a Project, goal: &'a ProjectGoal, links: &'a TaskLinks) -> GoalDetail<'a> {
    let id = goal.id.as_str();
    GoalDetail {
        goal,
        tasks: links.progress([id]),
        linked_tasks: links.of_goal(id),
        backlog: project.backlog.iter().filter(|b| b.goal.as_deref() == Some(id)).map(BacklogRow::of).collect(),
        decisions: project.decisions.iter().filter(|d| d.goals.iter().any(|g| g == id)).map(DecisionRow::of).collect(),
        history: history(project, ProjectEntity::Goal, id),
    }
}

/// Gli ultimi eventi che riferiscono l'elemento.
fn history<'a>(project: &'a Project, entity: ProjectEntity, id: &str) -> Vec<EventRow<'a>> {
    let mentions = |e: &&ProjectEvent| e.refs.iter().any(|r| r.entity == entity && r.id == id);
    let events: Vec<&ProjectEvent> = project.history.iter().filter(mentions).collect();
    last(&events, SNAPSHOT_EVENTS).iter().map(|e| EventRow::of(e)).collect()
}
