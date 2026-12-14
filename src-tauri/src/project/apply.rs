//! L'unica funzione pura che cambia il contenuto del progetto: applica in
//! ordine le operazioni a una copia e restituisce la copia con gli eventi della
//! storia. La stessa funzione valida (si scarta il risultato) e applica (lo si
//! tiene): una proposta passa la validazione alla creazione e di nuovo
//! all'approvazione, sullo stato di quel momento. Tutto o niente: al primo
//! errore il progetto di partenza resta com'era.
//!
//! - `milestones`, `goals`, `backlog`, `decisions`: le operazioni per tipo;
//! - `replan`: la regola delle milestone congelate.

mod backlog;
mod decisions;
mod goals;
mod milestones;
mod replan;

use super::history::Events;
use super::links::TaskLinks;
use super::model::{Project, ProjectAuthor, ProjectEvent};
use super::ops::ProjectOp;
use crate::validate::{ErrorCode, ValidationError};

/// Operazioni in una proposta.
pub const OPS_MAX: usize = 100;
/// Elementi di ogni tipo nel progetto: tengono limitato il file.
pub const MILESTONES_MAX: usize = 100;
pub const GOALS_MAX: usize = 500;
pub const BACKLOG_MAX: usize = 2_000;
pub const DECISIONS_MAX: usize = 1_000;
/// Obiettivi collegati a una decisione.
pub const DECISION_GOALS_MAX: usize = 50;

/// Il progetto dopo le operazioni e gli eventi che le raccontano.
#[derive(Debug)]
pub struct Applied {
    pub project: Project,
    pub events: Vec<ProjectEvent>,
}

/// Applica `ops` in ordine a una copia di `project`. `links` sono i task della
/// board collegati agli obiettivi (servono alla regola di rimozione). Un errore
/// porta l'indice dell'operazione (`operations[i]: ...`).
pub fn apply_ops(
    project: &Project,
    ops: &[ProjectOp],
    author: &ProjectAuthor,
    links: &TaskLinks,
    now: i64,
) -> Result<Applied, ValidationError> {
    if ops.is_empty() {
        return Err(ValidationError::new(ErrorCode::ProjectOpsEmpty));
    }
    if ops.len() > OPS_MAX {
        return Err(ValidationError::new(ErrorCode::ProjectOpsTooMany).max(OPS_MAX));
    }
    let mut next = project.clone();
    let mut events = Events::new(author, now);
    for (index, op) in ops.iter().enumerate() {
        apply_op(&mut next, op, links, &mut events).map_err(|e| e.in_operation(index))?;
    }
    Ok(Applied { project: next, events: events.into_vec() })
}

/// Un'azione diretta dell'utente: una sola operazione, senza indice nel
/// messaggio d'errore.
pub fn apply_one(
    project: &Project,
    op: &ProjectOp,
    author: &ProjectAuthor,
    links: &TaskLinks,
    now: i64,
) -> Result<Applied, ValidationError> {
    let mut next = project.clone();
    let mut events = Events::new(author, now);
    apply_op(&mut next, op, links, &mut events)?;
    Ok(Applied { project: next, events: events.into_vec() })
}

fn apply_op(p: &mut Project, op: &ProjectOp, links: &TaskLinks, ev: &mut Events) -> Result<(), ValidationError> {
    match op {
        ProjectOp::CreateMilestone { id, title, description, target_date } => {
            milestones::create(p, ev, milestones::NewMilestone { id, title, description, target_date })
        }
        ProjectOp::UpdateMilestone { id, set, replan } => milestones::update(p, ev, id, set, replan.as_ref()),
        ProjectOp::SetMilestoneState { id, state, replan } => milestones::set_state(p, ev, id, *state, replan.as_ref()),
        ProjectOp::ReorderRoadmap { order } => milestones::reorder(p, ev, order),
        ProjectOp::RemoveMilestone { id, replan } => milestones::remove(p, ev, id, replan.as_ref()),
        ProjectOp::CreateGoal { id, title, description, milestone, replan } => {
            goals::create(p, ev, goals::NewGoal { id, title, description, milestone }, replan.as_ref())
        }
        ProjectOp::UpdateGoal { id, set, replan } => goals::update(p, ev, id, set, replan.as_ref()),
        ProjectOp::RemoveGoal { id, replan } => goals::remove(p, ev, links, id, replan.as_ref()),
        ProjectOp::CreateBacklogItem { id, kind, title, body, goal, state } => {
            backlog::create(p, ev, backlog::NewItem { id, kind: *kind, title, body, goal, state: *state })
        }
        ProjectOp::UpdateBacklogItem { id, set } => backlog::update(p, ev, id, set),
        ProjectOp::RemoveBacklogItem { id } => backlog::remove(p, ev, id),
        ProjectOp::AddDecision { id, title, context, decision, alternatives, goals } => {
            decisions::add(p, ev, decisions::NewDecision { id, title, context, decision, alternatives, goals })
        }
        ProjectOp::SupersedeDecision { id, by } => decisions::supersede(p, ev, id, by),
    }
}

/// Errore di un limite di elementi raggiunto (`what` e' il nome dell'elenco).
fn limit_reached(what: &str, max: usize) -> ValidationError {
    ValidationError::new(ErrorCode::ProjectLimitReached).value(what).max(max)
}

fn duplicate(id: &str) -> ValidationError {
    ValidationError::new(ErrorCode::ProjectIdDuplicate).value(id)
}

/// Posizione dell'elemento con `id` in `list`, o l'errore `missing` che lo nomina.
fn position<T>(list: &[T], id: &str, key: fn(&T) -> &str, missing: ErrorCode) -> Result<usize, ValidationError> {
    list.iter().position(|item| key(item) == id).ok_or_else(|| ValidationError::new(missing).value(id))
}

impl Project {
    fn milestone_position(&self, id: &str) -> Result<usize, ValidationError> {
        position(&self.milestones, id, |m| &m.id, ErrorCode::ProjectMilestoneNotFound)
    }

    fn goal_position(&self, id: &str) -> Result<usize, ValidationError> {
        position(&self.goals, id, |g| &g.id, ErrorCode::ProjectGoalNotFound)
    }

    fn backlog_position(&self, id: &str) -> Result<usize, ValidationError> {
        position(&self.backlog, id, |b| &b.id, ErrorCode::ProjectBacklogItemNotFound)
    }

    fn decision_position(&self, id: &str) -> Result<usize, ValidationError> {
        position(&self.decisions, id, |d| &d.id, ErrorCode::ProjectDecisionNotFound)
    }
}

#[cfg(test)]
mod tests;
