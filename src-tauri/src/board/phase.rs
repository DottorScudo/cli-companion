//! Fase di un task in corso come la mostra la coda: Prepara, Lavora, Verifica,
//! Consegna. Si deriva dallo stato del task (mai salvata, solo nella vista per il
//! frontend). "Aspetta te" (`needs_input`, `idle`, `awaiting_answer`) non e' una
//! fase: e' un segno sopra la fase, che resta quella in cui il worker si e' fermato.

use super::{E2eStatus, RunPhase, Task, TaskKind, TaskState, WorkerActivity};
use serde::Serialize;
use ts_rs::TS;

/// Fase di un task `running`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TaskPhase {
    /// L'app prepara worktree e setup: nessun worker ancora (`RunPhase::Preparing`).
    Preparing,
    /// Il worker lavora.
    Working,
    /// Un'esecuzione E2E del task e' in corso.
    Verifying,
    /// Il worker consegna il lavoro verificato (`worker_status: delivering`).
    Delivering,
}

impl Task {
    /// Fase del task se e' in corso; `None` negli altri stati.
    pub fn phase(&self) -> Option<TaskPhase> {
        let TaskState::Running(run) = self.state() else { return None };
        match &run.phase {
            RunPhase::Preparing { .. } => Some(TaskPhase::Preparing),
            RunPhase::Live { worker, .. } => {
                let gated = self.kind == TaskKind::Work && self.e2e;
                Some(live_phase(*worker, self.e2e_run.as_ref().map(|r| r.status), gated))
            }
        }
    }
}

/// Fase di un worker vivo. Un E2E in corso e' sempre "Verifica". La consegna e'
/// lo stato `Delivering` del worker oppure, per un task marcato E2E (`gated`),
/// l'ultima esecuzione passata: cosi' la fase resta "Consegna" anche mentre il
/// worker aspetta un permesso a meta' consegna (il `gh pr merge`, per esempio).
pub fn live_phase(worker: WorkerActivity, e2e: Option<E2eStatus>, gated: bool) -> TaskPhase {
    match e2e {
        Some(E2eStatus::Running) => TaskPhase::Verifying,
        _ if worker == WorkerActivity::Delivering => TaskPhase::Delivering,
        Some(E2eStatus::Passed) if gated => TaskPhase::Delivering,
        _ => TaskPhase::Working,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{E2eRun, Run, TaskStatus};
    use WorkerActivity::{AwaitingAnswer, Delivering, NeedsInput, Running, Starting};

    fn live(worker: WorkerActivity) -> Task {
        let mut t = Task::default();
        let phase = RunPhase::Live { session: "w1".into(), worker };
        t.set_state(TaskState::Running(Run { started_at: 1, previous_attempt: None, phase }));
        t
    }

    fn with_run(mut t: Task, status: E2eStatus) -> Task {
        let mut run = E2eRun::started("r1".into(), "junit.xml".into(), 1);
        run.status = status;
        t.e2e_run = Some(run);
        t
    }

    #[test]
    fn only_a_running_task_has_a_phase() {
        let mut t = Task::default();
        for status in [TaskStatus::Queued, TaskStatus::Done, TaskStatus::Failed] {
            t.set_status(status);
            assert_eq!(t.phase(), None, "{status:?}");
        }
        t.set_status(TaskStatus::Running);
        assert_eq!(t.phase(), Some(TaskPhase::Preparing), "in preparazione");
    }

    #[test]
    fn a_live_worker_works_until_it_verifies_or_delivers() {
        for worker in [Starting, Running, NeedsInput, AwaitingAnswer] {
            assert_eq!(live(worker).phase(), Some(TaskPhase::Working), "{worker:?}");
        }
        assert_eq!(live(Delivering).phase(), Some(TaskPhase::Delivering));
    }

    #[test]
    fn a_running_e2e_is_verification_whatever_the_worker_does() {
        for worker in [Running, NeedsInput, Delivering] {
            assert_eq!(with_run(live(worker), E2eStatus::Running).phase(), Some(TaskPhase::Verifying), "{worker:?}");
        }
    }

    #[test]
    fn a_passed_e2e_of_a_marked_task_keeps_the_delivery_phase_while_the_worker_waits() {
        let mut marked = with_run(live(NeedsInput), E2eStatus::Passed);
        marked.e2e = true;
        assert_eq!(marked.phase(), Some(TaskPhase::Delivering));
        let unmarked = with_run(live(NeedsInput), E2eStatus::Passed);
        assert_eq!(unmarked.phase(), Some(TaskPhase::Working), "E2E non richiesto: nessuna consegna dedotta");
        let mut review = marked.clone();
        review.kind = TaskKind::Review;
        assert_eq!(review.phase(), Some(TaskPhase::Working), "una review non consegna");
    }

    #[test]
    fn a_failed_e2e_sends_the_worker_back_to_work() {
        for status in [E2eStatus::Failed, E2eStatus::Error] {
            let mut t = with_run(live(Running), status);
            t.e2e = true;
            assert_eq!(t.phase(), Some(TaskPhase::Working), "{status:?}");
        }
    }

    #[test]
    fn phases_keep_their_wire_strings() {
        let all = [TaskPhase::Preparing, TaskPhase::Working, TaskPhase::Verifying, TaskPhase::Delivering];
        let names: Vec<_> = all.iter().map(|p| serde_json::to_value(p).unwrap()).collect();
        assert_eq!(names, ["preparing", "working", "verifying", "delivering"]);
    }
}
