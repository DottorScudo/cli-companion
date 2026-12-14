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
//! - `commands`: i comandi Tauri, l'evento `project-update` e `submit_proposal`.
//!
//! Dipendenze: `store` (persistenza), `validate` (errori e id del workspace),
//! `board` (solo la regola degli id dei task e l'id ricavato da un titolo),
//! `workspaces` (l'interruttore e l'esistenza del workspace, nei comandi).
//! Nessuno dipende da `project` salvo la composizione (`lib.rs`) e la rimozione
//! di un workspace.

mod apply;
pub mod commands;
mod direct;
mod error;
mod fields;
mod files;
mod history;
mod model;
mod ops;
mod proposals;
mod state;
mod view;

pub use commands::forget_workspace;
pub use state::ProjectState;
