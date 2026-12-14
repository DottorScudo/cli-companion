//! Operazioni sugli elementi del backlog. La fonte di un elemento nuovo e' chi
//! porta la modifica (utente, task o PM).

use super::super::fields::{self, TEXT_MAX};
use super::super::history::Events;
use super::super::model::{BacklogItem, BacklogKind, BacklogState, Project, ProjectEntity, ProjectEventKind};
use super::super::ops::BacklogPatch;
use super::{duplicate, limit_reached, BACKLOG_MAX};
use crate::validate::{ErrorCode, ValidationError};

pub(super) struct NewItem<'a> {
    pub id: &'a str,
    pub kind: BacklogKind,
    pub title: &'a str,
    pub body: &'a str,
    pub goal: &'a Option<String>,
    pub state: Option<BacklogState>,
}

pub(super) fn create(p: &mut Project, ev: &mut Events, new: NewItem) -> Result<(), ValidationError> {
    fields::check_id(new.id)?;
    if p.backlog.iter().any(|b| b.id == new.id) {
        return Err(duplicate(new.id));
    }
    if p.backlog.len() >= BACKLOG_MAX {
        return Err(limit_reached("backlog items", BACKLOG_MAX));
    }
    if let Some(goal) = new.goal {
        p.goal_position(goal)?;
    }
    let item = BacklogItem {
        id: new.id.to_string(),
        kind: new.kind,
        title: fields::title(new.title)?,
        body: fields::optional("body", new.body, TEXT_MAX)?,
        goal: new.goal.clone(),
        state: new.state.unwrap_or_default(),
        source: ev.author().clone(),
        created_at: ev.at(),
    };
    ev.on(ProjectEventKind::BacklogCreated, ProjectEntity::Backlog, &item.id, &item.title);
    p.backlog.push(item);
    Ok(())
}

/// Portare un elemento a `closed` e' una chiusura (evento a se').
pub(super) fn update(p: &mut Project, ev: &mut Events, id: &str, set: &BacklogPatch) -> Result<(), ValidationError> {
    let index = p.backlog_position(id)?;
    if *set == BacklogPatch::default() {
        return Err(ValidationError::new(ErrorCode::ProjectPatchEmpty));
    }
    let title = set.title.as_deref().map(fields::title).transpose()?;
    let body = set.body.as_deref().map(|b| fields::optional("body", b, TEXT_MAX)).transpose()?;
    if let Some(Some(goal)) = &set.goal {
        p.goal_position(goal)?;
    }
    let item = &mut p.backlog[index];
    let closes = set.state == Some(BacklogState::Closed) && item.state != BacklogState::Closed;
    if let Some(kind) = set.kind {
        item.kind = kind;
    }
    if let Some(title) = title {
        item.title = title;
    }
    if let Some(body) = body {
        item.body = body;
    }
    if let Some(goal) = &set.goal {
        item.goal = goal.clone();
    }
    if let Some(state) = set.state {
        item.state = state;
    }
    let kind = if closes { ProjectEventKind::BacklogClosed } else { ProjectEventKind::BacklogUpdated };
    ev.on(kind, ProjectEntity::Backlog, id, &item.title);
    Ok(())
}

pub(super) fn remove(p: &mut Project, ev: &mut Events, id: &str) -> Result<(), ValidationError> {
    let index = p.backlog_position(id)?;
    let item = p.backlog.remove(index);
    ev.on(ProjectEventKind::BacklogRemoved, ProjectEntity::Backlog, id, &item.title);
    Ok(())
}
