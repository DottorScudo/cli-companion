//! Operazioni sulle milestone: creazione, modifica, stato, ordine della roadmap
//! e rimozione.

use super::super::fields::{self, TEXT_MAX};
use super::super::history::Events;
use super::super::model::{Milestone, MilestoneState, Project, ProjectEntity, ProjectEventKind, ProjectRef};
use super::super::ops::{MilestonePatch, Replan};
use super::{duplicate, limit_reached, replan, MILESTONES_MAX};
use crate::validate::{ErrorCode, ValidationError};
use std::collections::HashSet;

/// Separatore degli id nel testo dell'evento di riordino.
const ORDER_SEPARATOR: &str = ", ";

pub(super) struct NewMilestone<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub target_date: &'a Option<String>,
}

pub(super) fn create(p: &mut Project, ev: &mut Events, new: NewMilestone) -> Result<(), ValidationError> {
    fields::check_id(new.id)?;
    if p.milestones.iter().any(|m| m.id == new.id) {
        return Err(duplicate(new.id));
    }
    if p.milestones.len() >= MILESTONES_MAX {
        return Err(limit_reached("milestones", MILESTONES_MAX));
    }
    let milestone = Milestone {
        id: new.id.to_string(),
        title: fields::title(new.title)?,
        description: fields::optional("description", new.description, TEXT_MAX)?,
        target_date: new.target_date.as_deref().map(fields::date).transpose()?,
        state: MilestoneState::Draft,
    };
    ev.on(ProjectEventKind::MilestoneCreated, ProjectEntity::Milestone, &milestone.id, &milestone.title);
    p.milestones.push(milestone);
    Ok(())
}

/// Campi di una patch gia' validati.
struct Changes {
    title: Option<String>,
    description: Option<String>,
    target_date: Option<Option<String>>,
}

fn validated(set: &MilestonePatch) -> Result<Changes, ValidationError> {
    if *set == MilestonePatch::default() {
        return Err(ValidationError::new(ErrorCode::ProjectPatchEmpty));
    }
    Ok(Changes {
        title: set.title.as_deref().map(fields::title).transpose()?,
        description: set.description.as_deref().map(|d| fields::optional("description", d, TEXT_MAX)).transpose()?,
        target_date: set.target_date.as_ref().map(|d| d.as_deref().map(fields::date).transpose()).transpose()?,
    })
}

/// La data e' un impegno della milestone congelata; titolo e descrizione no.
pub(super) fn update(
    p: &mut Project,
    ev: &mut Events,
    id: &str,
    set: &MilestonePatch,
    replan_with: Option<&Replan>,
) -> Result<(), ValidationError> {
    let index = p.milestone_position(id)?;
    let changes = validated(set)?;
    let date_changes = changes.target_date.as_ref().is_some_and(|d| *d != p.milestones[index].target_date);
    let touched: &[&str] = if date_changes { &[id] } else { &[] };
    replan::check(p, ev, touched, replan_with, ProjectRef::new(ProjectEntity::Milestone, id))?;
    let milestone = &mut p.milestones[index];
    if let Some(title) = changes.title {
        milestone.title = title;
    }
    if let Some(description) = changes.description {
        milestone.description = description;
    }
    if let Some(target_date) = changes.target_date {
        milestone.target_date = target_date;
    }
    ev.on(ProjectEventKind::MilestoneUpdated, ProjectEntity::Milestone, id, &milestone.title);
    Ok(())
}

/// Congela (draft -> frozen), scongela (frozen -> draft: rilascia l'impegno,
/// quindi e' una ripianificazione) o chiude (draft o frozen -> done).
pub(super) fn set_state(
    p: &mut Project,
    ev: &mut Events,
    id: &str,
    to: MilestoneState,
    replan_with: Option<&Replan>,
) -> Result<(), ValidationError> {
    let index = p.milestone_position(id)?;
    let from = p.milestones[index].state;
    let kind = match (from, to) {
        (MilestoneState::Draft, MilestoneState::Frozen) => ProjectEventKind::MilestoneFrozen,
        (MilestoneState::Frozen, MilestoneState::Draft) => ProjectEventKind::MilestoneUnfrozen,
        (MilestoneState::Draft | MilestoneState::Frozen, MilestoneState::Done) => ProjectEventKind::MilestoneDone,
        _ => {
            let transition = format!("{id}: {} -> {}", from.as_str(), to.as_str());
            return Err(ValidationError::new(ErrorCode::ProjectMilestoneTransition).value(transition));
        }
    };
    let touched: &[&str] = if kind == ProjectEventKind::MilestoneUnfrozen { &[id] } else { &[] };
    replan::check(p, ev, touched, replan_with, ProjectRef::new(ProjectEntity::Milestone, id))?;
    let milestone = &mut p.milestones[index];
    milestone.state = to;
    ev.on(kind, ProjectEntity::Milestone, id, &milestone.title);
    Ok(())
}

/// Nuovo ordine della roadmap: ogni milestone esattamente una volta.
pub(super) fn reorder(p: &mut Project, ev: &mut Events, order: &[String]) -> Result<(), ValidationError> {
    let invalid = || ValidationError::new(ErrorCode::ProjectRoadmapOrderInvalid);
    if order.len() != p.milestones.len() {
        return Err(invalid());
    }
    let mut seen = HashSet::with_capacity(order.len());
    for id in order {
        p.milestone_position(id)?;
        if !seen.insert(id.as_str()) {
            return Err(invalid());
        }
    }
    let mut rest = std::mem::take(&mut p.milestones);
    for id in order {
        if let Some(index) = rest.iter().position(|m| &m.id == id) {
            p.milestones.push(rest.swap_remove(index));
        }
    }
    ev.push(ProjectEventKind::RoadmapReordered, &order.join(ORDER_SEPARATOR), Vec::new());
    Ok(())
}

/// Solo una milestone senza obiettivi; congelata, e' una ripianificazione.
pub(super) fn remove(
    p: &mut Project,
    ev: &mut Events,
    id: &str,
    replan_with: Option<&Replan>,
) -> Result<(), ValidationError> {
    let index = p.milestone_position(id)?;
    if p.goals.iter().any(|g| g.milestone.as_deref() == Some(id)) {
        return Err(ValidationError::new(ErrorCode::ProjectMilestoneHasGoals).value(id));
    }
    replan::check(p, ev, &[id], replan_with, ProjectRef::new(ProjectEntity::Milestone, id))?;
    let milestone = p.milestones.remove(index);
    ev.on(ProjectEventKind::MilestoneRemoved, ProjectEntity::Milestone, id, &milestone.title);
    Ok(())
}
