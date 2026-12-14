//! La storia del progetto: eventi solo in aggiunta, con un tetto alle voci
//! conservate nel file (le piu' vecchie escono per prime).

use super::model::{Project, ProjectAuthor, ProjectEntity, ProjectEvent, ProjectEventKind, ProjectRef};
use crate::validate::clip_with_ellipsis;

/// Voci della storia conservate nel file.
pub const HISTORY_MAX: usize = 1_000;
/// Caratteri del testo breve di un evento.
pub const EVENT_TEXT_MAX: usize = 200;

/// Gli eventi di una modifica, raccolti mentre la si applica: chi la porta e
/// quando, uguali per tutti.
pub struct Events {
    author: ProjectAuthor,
    at: i64,
    list: Vec<ProjectEvent>,
}

impl Events {
    pub fn new(author: &ProjectAuthor, at: i64) -> Self {
        Self { author: author.clone(), at, list: Vec::new() }
    }

    /// Evento su un elemento.
    pub fn on(&mut self, kind: ProjectEventKind, entity: ProjectEntity, id: &str, text: &str) {
        self.push(kind, text, vec![ProjectRef::new(entity, id)]);
    }

    pub fn push(&mut self, kind: ProjectEventKind, text: &str, refs: Vec<ProjectRef>) {
        self.list.push(ProjectEvent {
            at: self.at,
            kind,
            text: clip_with_ellipsis(text, EVENT_TEXT_MAX),
            refs,
            author: self.author.clone(),
        });
    }

    /// Chi porta la modifica.
    pub fn author(&self) -> &ProjectAuthor {
        &self.author
    }

    /// Istante della modifica.
    pub fn at(&self) -> i64 {
        self.at
    }

    pub fn into_vec(self) -> Vec<ProjectEvent> {
        self.list
    }
}

impl Project {
    /// Aggiunge gli eventi alla storia, tiene le ultime `HISTORY_MAX` voci e
    /// segna l'istante della modifica.
    pub(super) fn record(&mut self, events: Vec<ProjectEvent>, now: i64) {
        self.history.extend(events);
        let excess = self.history.len().saturating_sub(HISTORY_MAX);
        self.history.drain(..excess);
        self.updated_at = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(n: usize) -> ProjectEvent {
        let mut events = Events::new(&ProjectAuthor::User, n as i64);
        events.push(ProjectEventKind::GoalCreated, &format!("e{n}"), Vec::new());
        events.into_vec().remove(0)
    }

    #[test]
    fn the_history_keeps_only_the_newest_entries() {
        let mut project = Project::default();
        project.record((0..HISTORY_MAX - 1).map(event).collect(), 5);
        assert_eq!(project.history.len(), HISTORY_MAX - 1);
        project.record((HISTORY_MAX - 1..HISTORY_MAX + 2).map(event).collect(), 9);
        assert_eq!(project.history.len(), HISTORY_MAX);
        assert_eq!(project.history.first().unwrap().text, "e2");
        assert_eq!(project.history.last().unwrap().text, format!("e{}", HISTORY_MAX + 1));
        assert_eq!(project.updated_at, 9);
    }

    #[test]
    fn event_texts_are_short_and_carry_author_and_instant() {
        let mut events = Events::new(&ProjectAuthor::Task { id: "t1".into() }, 42);
        events.on(ProjectEventKind::BacklogCreated, ProjectEntity::Backlog, "b1", &"x".repeat(EVENT_TEXT_MAX + 5));
        let event = &events.into_vec()[0];
        assert_eq!(event.text.chars().count(), EVENT_TEXT_MAX + 1);
        assert!(event.text.ends_with('…'));
        assert_eq!((event.at, &event.author), (42, &ProjectAuthor::Task { id: "t1".into() }));
        assert_eq!(event.refs, [ProjectRef::new(ProjectEntity::Backlog, "b1")]);
    }
}
