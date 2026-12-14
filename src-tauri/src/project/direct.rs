//! Le azioni dirette dell'utente dall'interfaccia, senza proposta: aggiungere
//! un elemento al backlog (in inbox) e chiuderne uno. Passano dalla stessa
//! `apply_one` delle proposte, quindi dalle stesse regole e dagli stessi eventi.

use super::apply::apply_one;
use super::links::TaskLinks;
use super::model::{BacklogKind, BacklogState, Project, ProjectAuthor};
use super::ops::{BacklogPatch, ProjectOp};
use crate::board::id_from_title;
use crate::validate::ValidationError;

impl Project {
    /// Nuovo elemento del backlog dell'utente, in inbox, con l'id ricavato dal
    /// titolo; ritorna l'id.
    pub fn add_backlog_item(
        &mut self,
        kind: BacklogKind,
        title: &str,
        body: &str,
        now: i64,
    ) -> Result<String, ValidationError> {
        let id = id_from_title(title, &|id| self.backlog.iter().any(|b| b.id == id));
        let op = ProjectOp::CreateBacklogItem {
            id: id.clone(),
            kind,
            title: title.to_string(),
            body: body.to_string(),
            goal: None,
            state: None,
        };
        self.apply_direct(&op, now)?;
        Ok(id)
    }

    /// Chiude l'elemento; uno gia' chiuso resta com'e' (nessun evento): un
    /// doppio clic non scrive due volte la storia.
    pub fn close_backlog_item(&mut self, id: &str, now: i64) -> Result<(), ValidationError> {
        if self.backlog.iter().any(|b| b.id == id && b.state == BacklogState::Closed) {
            return Ok(());
        }
        let set = BacklogPatch { state: Some(BacklogState::Closed), ..BacklogPatch::default() };
        self.apply_direct(&ProjectOp::UpdateBacklogItem { id: id.to_string(), set }, now)
    }

    /// Le azioni dirette toccano solo il backlog, mai la rimozione di un
    /// obiettivo: i task collegati non servono.
    fn apply_direct(&mut self, op: &ProjectOp, now: i64) -> Result<(), ValidationError> {
        let applied = apply_one(self, op, &ProjectAuthor::User, &TaskLinks::default(), now)?;
        *self = applied.project;
        self.record(applied.events, now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::model::ProjectEventKind;
    use crate::validate::ErrorCode;

    const NOW: i64 = 1_800_000_000_000;

    #[test]
    fn the_user_adds_items_to_the_inbox_with_ids_from_the_title() {
        let mut project = Project::default();
        let first = project.add_backlog_item(BacklogKind::Bug, " Crash all'avvio ", "Stack...", NOW).unwrap();
        let second = project.add_backlog_item(BacklogKind::Idea, "Crash all avvio", "", NOW).unwrap();
        assert_eq!((first.as_str(), second.as_str()), ("crash-all-avvio", "crash-all-avvio-2"));
        let item = &project.backlog[0];
        assert_eq!((item.title.as_str(), item.body.as_str()), ("Crash all'avvio", "Stack..."));
        assert_eq!((item.state, &item.source, item.created_at), (BacklogState::Inbox, &ProjectAuthor::User, NOW));
        assert_eq!(project.history[0].kind, ProjectEventKind::BacklogCreated);
        let e = project.add_backlog_item(BacklogKind::Bug, "  ", "", NOW).unwrap_err();
        assert_eq!(e.message_it(), "campo obbligatorio mancante: title");
        assert_eq!(project.backlog.len(), 2);
    }

    #[test]
    fn closing_twice_records_one_closure() {
        let mut project = Project::default();
        let id = project.add_backlog_item(BacklogKind::Debt, "Refactor", "", NOW).unwrap();
        project.close_backlog_item(&id, NOW + 1).unwrap();
        let closed = project.clone();
        project.close_backlog_item(&id, NOW + 2).unwrap();
        assert_eq!(project, closed);
        assert_eq!(project.backlog[0].state, BacklogState::Closed);
        assert_eq!(project.history.last().unwrap().kind, ProjectEventKind::BacklogClosed);
        let e = project.close_backlog_item("nope", NOW).unwrap_err();
        assert_eq!(e.code(), ErrorCode::ProjectBacklogItemNotFound);
    }
}
