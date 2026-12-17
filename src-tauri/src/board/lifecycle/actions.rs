//! Tabella delle azioni: cosa si puo' fare a un task in ciascuno stato. E'
//! l'unico posto che lo dice: le guardie delle operazioni, i messaggi di errore
//! e `allowed_actions` della vista leggono tutti `permits`.

use super::super::TaskStatus;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Azione dell'utente su un task (comando `task_action`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TaskAction {
    /// `failed` -> `queued`, in fondo alla coda.
    Retry,
    /// `failed` -> `done` a mano.
    MarkDone,
    /// `running` -> `failed`, il tab del worker si chiude.
    Stop,
    /// Toglie il task.
    Delete,
    /// Toglie il task e i task non `done` che ne dipendono.
    DeleteCascade,
    /// `queued` in testa alla coda.
    ToTop,
    /// "Metti in stand-by": `queued` -> `standby`, lo scheduler non lo avvia.
    Standby,
    /// "Rilascia": `standby` -> `queued`, in fondo alla coda.
    Release,
    /// "Riprova in stand-by": `failed` -> `standby`, in fondo alla coda.
    RetryStandby,
}

impl TaskAction {
    pub const ALL: [TaskAction; 9] = [
        TaskAction::Retry,
        TaskAction::RetryStandby,
        TaskAction::MarkDone,
        TaskAction::Stop,
        TaskAction::Release,
        TaskAction::Standby,
        TaskAction::Delete,
        TaskAction::DeleteCascade,
        TaskAction::ToTop,
    ];
}

/// Un'operazione che guarda lo stato del task: le azioni dell'utente piu' le
/// modifiche e il riordino, che non sono azioni di `task_action`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Action(TaskAction),
    /// Modifica dei campi della specifica.
    Edit,
    /// Riordino della coda (`move_task`).
    Reorder,
}

impl Op {
    /// Cosa si fa al task, per i messaggi di errore ("... can be <verb>").
    pub(super) fn verb(self) -> &'static str {
        match self {
            Op::Action(TaskAction::Retry) => "retried",
            Op::Action(TaskAction::MarkDone) => "marked done",
            Op::Action(TaskAction::Stop) => "stopped",
            Op::Action(TaskAction::Delete | TaskAction::DeleteCascade) => "deleted",
            Op::Action(TaskAction::ToTop) => "moved to the top",
            Op::Action(TaskAction::Standby) => "put on standby",
            Op::Action(TaskAction::Release) => "released",
            Op::Action(TaskAction::RetryStandby) => "retried on standby",
            Op::Edit => "updated",
            Op::Reorder => "reordered",
        }
    }

    /// Gli stati in cui l'operazione e' permessa, per i messaggi di errore ("queued, standby or failed").
    pub(super) fn allowed(self) -> String {
        let names: Vec<&str> =
            TaskStatus::ALL.into_iter().filter(|s| permits(*s, self)).map(TaskStatus::as_str).collect();
        match names.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
            _ => names.concat(),
        }
    }
}

/// La tabella: `op` e' permessa su un task in `status`?
///
/// - `queued`: in testa, metti in stand-by, elimina (anche a cascata), modifica, riordina;
/// - `standby`: rilascia, elimina (anche a cascata), modifica; non si riordina
///   (al rilascio va comunque in fondo alla coda);
/// - `running`: ferma;
/// - `failed`: riprova (anche in stand-by), segna come fatto, elimina (anche a cascata), modifica;
/// - `done`: niente.
pub fn permits(status: TaskStatus, op: Op) -> bool {
    use TaskAction::{Delete, DeleteCascade, MarkDone, Release, Retry, RetryStandby, Standby, Stop, ToTop};
    matches!(
        (status, op),
        (TaskStatus::Queued, Op::Action(ToTop | Standby | Delete | DeleteCascade) | Op::Edit | Op::Reorder)
            | (TaskStatus::Standby, Op::Action(Release | Delete | DeleteCascade) | Op::Edit)
            | (TaskStatus::Running, Op::Action(Stop))
            | (TaskStatus::Failed, Op::Action(Retry | RetryStandby | MarkDone | Delete | DeleteCascade) | Op::Edit)
    )
}

#[cfg(test)]
mod tests;
