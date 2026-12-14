//! La vista del progetto per gli agenti (tool `get_project`): un'istantanea
//! compatta, fatta per stare comodamente nel contesto di un modello, e il
//! dettaglio completo di un elemento per id (`detail`). Pura: riceve il
//! progetto e i task della board collegati agli obiettivi.
//!
//! L'istantanea taglia di proposito: niente descrizioni e corpi (sono nel
//! dettaglio), solo gli obiettivi aperti fuori dalla roadmap, il backlog
//! aperto fino a `SNAPSHOT_BACKLOG` voci, le ultime decisioni ed eventi.

mod detail;

pub use detail::detail;

use super::links::{Progress, TaskLinks};
use super::model::{
    BacklogItem, BacklogKind, BacklogState, GoalState, MilestoneState, Project, ProjectAuthor, ProjectDecision,
    ProjectEvent, ProjectEventKind, ProjectGoal, ProjectProposal,
};
use crate::validate::clip_with_ellipsis;
use serde::Serialize;

/// Decisioni nell'istantanea: le piu' recenti.
pub const SNAPSHOT_DECISIONS: usize = 10;
/// Eventi della storia nell'istantanea e nel dettaglio: i piu' recenti.
pub const SNAPSHOT_EVENTS: usize = 20;
/// Elementi aperti del backlog nell'istantanea; gli altri si contano soltanto.
pub const SNAPSHOT_BACKLOG: usize = 100;
/// Caratteri di un testo lungo (decisione, motivo) nell'istantanea.
pub const EXCERPT_MAX: usize = 300;

/// L'istantanea del progetto restituita da `get_project` senza argomenti.
#[derive(Debug, Serialize)]
pub struct Snapshot<'a> {
    enabled: bool,
    /// Le milestone nell'ordine della roadmap.
    roadmap: Vec<MilestoneRow<'a>>,
    /// Gli obiettivi aperti fuori da ogni milestone.
    goals_without_milestone: Vec<GoalRow<'a>>,
    /// Prima l'inbox, poi il backlog accolto; i chiusi non compaiono.
    backlog: Vec<BacklogRow<'a>>,
    /// Elementi aperti oltre `SNAPSHOT_BACKLOG`, non elencati.
    #[serde(skip_serializing_if = "is_zero")]
    backlog_not_shown: usize,
    /// Le ultime decisioni, dalla meno recente.
    decisions: Vec<DecisionRow<'a>>,
    /// Gli ultimi eventi, dal meno recente.
    history: Vec<EventRow<'a>>,
    pending_proposals: Vec<ProposalRow<'a>>,
}

#[derive(Debug, Serialize)]
struct MilestoneRow<'a> {
    id: &'a str,
    title: &'a str,
    state: MilestoneState,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_date: Option<&'a str>,
    /// Task collegati ai suoi obiettivi: fatti e totali.
    tasks: Progress,
    goals: Vec<GoalRow<'a>>,
}

#[derive(Debug, Serialize)]
pub(super) struct GoalRow<'a> {
    id: &'a str,
    title: &'a str,
    state: GoalState,
    tasks: Progress,
}

impl<'a> GoalRow<'a> {
    pub(super) fn of(goal: &'a ProjectGoal, links: &TaskLinks) -> Self {
        Self { id: &goal.id, title: &goal.title, state: goal.state, tasks: links.progress([goal.id.as_str()]) }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct BacklogRow<'a> {
    id: &'a str,
    kind: BacklogKind,
    title: &'a str,
    state: BacklogState,
    #[serde(skip_serializing_if = "Option::is_none")]
    goal: Option<&'a str>,
}

impl<'a> BacklogRow<'a> {
    pub(super) fn of(item: &'a BacklogItem) -> Self {
        Self { id: &item.id, kind: item.kind, title: &item.title, state: item.state, goal: item.goal.as_deref() }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct DecisionRow<'a> {
    id: &'a str,
    title: &'a str,
    /// La decisione, accorciata a `EXCERPT_MAX` caratteri.
    decision: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    superseded_by: Option<&'a str>,
}

impl<'a> DecisionRow<'a> {
    pub(super) fn of(decision: &'a ProjectDecision) -> Self {
        Self {
            id: &decision.id,
            title: &decision.title,
            decision: clip_with_ellipsis(&decision.decision, EXCERPT_MAX),
            superseded_by: decision.superseded_by.as_deref(),
        }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct EventRow<'a> {
    /// Istante in millisecondi.
    at: i64,
    kind: ProjectEventKind,
    text: &'a str,
    by: String,
    /// Gli elementi toccati, come `<tipo>:<id>`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    refs: Vec<String>,
}

impl<'a> EventRow<'a> {
    pub(super) fn of(event: &'a ProjectEvent) -> Self {
        Self {
            at: event.at,
            kind: event.kind,
            text: &event.text,
            by: author_label(&event.author),
            refs: event.refs.iter().map(|r| format!("{}:{}", r.entity.as_str(), r.id)).collect(),
        }
    }
}

#[derive(Debug, Serialize)]
struct ProposalRow<'a> {
    id: &'a str,
    by: String,
    reason: String,
    /// Numero di operazioni.
    operations: usize,
}

impl<'a> ProposalRow<'a> {
    fn of(proposal: &'a ProjectProposal) -> Self {
        Self {
            id: &proposal.id,
            by: author_label(&proposal.author),
            reason: clip_with_ellipsis(&proposal.reason, EXCERPT_MAX),
            operations: proposal.operations.len(),
        }
    }
}

/// Chi ha portato una modifica, in breve: `user`, `pm` o `task:<id>`.
fn author_label(author: &ProjectAuthor) -> String {
    match author {
        ProjectAuthor::User => "user".to_string(),
        ProjectAuthor::Pm => "pm".to_string(),
        ProjectAuthor::Task { id } => format!("task:{id}"),
    }
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Gli ultimi `n` elementi di `list`, nel loro ordine.
pub(super) fn last<T>(list: &[T], n: usize) -> &[T] {
    &list[list.len().saturating_sub(n)..]
}

/// L'istantanea del progetto; `enabled` e' l'interruttore del workspace.
pub fn snapshot<'a>(project: &'a Project, enabled: bool, links: &TaskLinks) -> Snapshot<'a> {
    let roadmap = project
        .milestones
        .iter()
        .map(|m| {
            let goals: Vec<&ProjectGoal> =
                project.goals.iter().filter(|g| g.milestone.as_deref() == Some(m.id.as_str())).collect();
            MilestoneRow {
                id: &m.id,
                title: &m.title,
                state: m.state,
                target_date: m.target_date.as_deref(),
                tasks: links.progress(goals.iter().map(|g| g.id.as_str())),
                goals: goals.into_iter().map(|g| GoalRow::of(g, links)).collect(),
            }
        })
        .collect();
    let goals_without_milestone = project
        .goals
        .iter()
        .filter(|g| g.milestone.is_none() && g.state == GoalState::Open)
        .map(|g| GoalRow::of(g, links))
        .collect();
    let open = [BacklogState::Inbox, BacklogState::Backlog]
        .into_iter()
        .flat_map(|state| project.backlog.iter().filter(move |b| b.state == state));
    let total_open = project.backlog.iter().filter(|b| b.state != BacklogState::Closed).count();
    let backlog: Vec<BacklogRow> = open.take(SNAPSHOT_BACKLOG).map(BacklogRow::of).collect();
    Snapshot {
        enabled,
        roadmap,
        goals_without_milestone,
        backlog_not_shown: total_open - backlog.len(),
        backlog,
        decisions: last(&project.decisions, SNAPSHOT_DECISIONS).iter().map(DecisionRow::of).collect(),
        history: last(&project.history, SNAPSHOT_EVENTS).iter().map(EventRow::of).collect(),
        pending_proposals: project.proposals.iter().map(ProposalRow::of).collect(),
    }
}

#[cfg(test)]
mod tests;
