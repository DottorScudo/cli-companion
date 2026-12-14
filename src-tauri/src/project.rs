//! Progetto: lo strato organizzativo sopra la coda dei task, opzionale per
//! workspace (`project_enabled`, spento di default). Una roadmap di milestone,
//! obiettivi, backlog (bug, idee, debito, feature), decisioni e una storia degli
//! eventi, tutto nei dati dell'app e non nel repository. Non tocca l'esecuzione:
//! scheduler, coda, branch, worktree e consegna non lo conoscono.
//! Documentazione: docs/PROJECT.MD.
//!
//! Le modifiche arrivano da proposte (l'agente propone, l'utente approva) o da
//! poche azioni dirette dell'utente; entrambe passano da `apply`.
//!
//! Un file per responsabilita':
//! - `model`: i DTO salvati (milestone, obiettivi, backlog, decisioni, proposte, storia);
//! - `ops`: le operazioni di una proposta e le loro patch;
//! - `fields`: la validazione dei campi (id, testi, date);
//! - `apply`: l'unica funzione pura che applica le operazioni (e le valida);
//! - `history`: gli eventi della storia, con il tetto delle voci;
//! - `proposals`: creare, sostituire, approvare e scartare una proposta (puro);
//! - `direct`: le azioni dirette dell'utente (puro);
//! - `error`: l'errore bilingue delle operazioni;
//! - `files`: i file `projects/<workspace_id>.json`;
//! - `state`: i progetti in memoria (caricamento pigro), stato gestito da Tauri;
//! - `view`: la vista per il frontend;
//! - `links`: i task della board collegati agli obiettivi (progresso, regola di
//!   rimozione) e la regola di chi puo' ricevere un task;
//! - `agent_view`: istantanea e dettaglio per gli agenti (tool `get_project`);
//! - `outcomes`: gli esiti dei task conclusi registrati nel progetto
//!   (completamenti degli obiettivi, follow-up nell'inbox, eventi);
//! - `goal_brief`: il contesto dell'obiettivo per il worker (blocco `goal` di `get_task`);
//! - `task_source`: la sorgente dei task collegati, registrata da `lib.rs`;
//! - `commands`: i comandi Tauri, l'evento `project-update`, `load`,
//!   `submit_proposal` (tool MCP) e `record_task_outcome` (automazione).
//!
//! Dipendenze: `store` (persistenza), `validate` (errori e id del workspace),
//! `board` (la regola degli id dei task, l'id ricavato da un titolo e lo stato
//! di un task), `workspaces` (l'interruttore e l'esistenza del workspace, nei
//! comandi). Dipendono da `project` la composizione (`lib.rs`), la rimozione di
//! un workspace e `automation` (tool MCP e collegamento dei task); i task
//! collegati arrivano dalla sorgente registrata, non da `automation`.

mod agent_view;
mod apply;
pub mod commands;
mod direct;
mod error;
mod fields;
mod files;
mod goal_brief;
mod history;
mod links;
mod model;
mod ops;
mod outcomes;
mod proposals;
mod state;
mod task_source;
mod view;

pub use agent_view::{detail, snapshot};
pub use apply::OPS_MAX;
pub use commands::forget_workspace;
pub use fields::{REASON_MAX, TITLE_MAX};
pub use links::{LinkedTask, TaskLinks};
pub use model::{Project, ProjectAuthor};
pub use ops::ProjectOp;
pub use outcomes::{TaskOutcome, TaskResult};
pub use proposals::ProposalRequest;
pub use state::ProjectState;
pub use task_source::{set_task_source, ProjectTasks};
