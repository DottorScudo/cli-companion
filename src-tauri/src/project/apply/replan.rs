//! La regola delle milestone congelate: perimetro (gli obiettivi che
//! contengono) e data sono un impegno. Un'operazione che li tocca passa solo
//! come ripianificazione esplicita (`replan` con un motivo), che resta nella
//! storia; un `replan` dove non serve e' rifiutato, perche' la storia non
//! registri ripianificazioni che non ci sono state.

use super::super::fields;
use super::super::history::Events;
use super::super::model::{MilestoneState, Project, ProjectEntity, ProjectEventKind, ProjectRef};
use super::super::ops::Replan;
use crate::validate::{ErrorCode, ValidationError};

/// Verifica la regola per un'operazione su `subject` che tocca perimetro o data
/// delle milestone `touched` (id inesistenti ignorati: li rifiuta chi le cerca).
/// Da chiamare prima di cambiare il progetto: vale lo stato di quel momento.
pub(super) fn check(
    p: &Project,
    ev: &mut Events,
    touched: &[&str],
    replan: Option<&Replan>,
    subject: ProjectRef,
) -> Result<(), ValidationError> {
    let mut frozen: Vec<&str> = Vec::new();
    for id in touched {
        let is_frozen = p.milestones.iter().any(|m| m.id == *id && m.state == MilestoneState::Frozen);
        if is_frozen && !frozen.contains(id) {
            frozen.push(id);
        }
    }
    match (frozen.first(), replan) {
        (None, None) => Ok(()),
        (None, Some(_)) => Err(ValidationError::new(ErrorCode::ProjectReplanUnneeded)),
        (Some(first), None) => Err(ValidationError::new(ErrorCode::ProjectMilestoneFrozen).value(*first)),
        (Some(_), Some(replan)) => {
            let reason = fields::reason("replan.reason", &replan.reason)?;
            let mut refs: Vec<ProjectRef> =
                frozen.iter().map(|id| ProjectRef::new(ProjectEntity::Milestone, id)).collect();
            if !refs.contains(&subject) {
                refs.push(subject);
            }
            ev.push(ProjectEventKind::Replanned, &reason, refs);
            Ok(())
        }
    }
}
