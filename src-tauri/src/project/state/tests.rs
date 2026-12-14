use super::*;
use crate::project::model::{BacklogKind, BacklogState};
use std::path::PathBuf;

const NOW: i64 = 1_800_000_000_000;
const WS: &str = "ws-1";

/// Cartella dei progetti di prova, non ancora creata.
fn temp_dir(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("cc-project-state-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    root.join("projects")
}

fn add_item(state: &ProjectState, dir: &Path, title: &str) -> Updated<String> {
    state.update(dir, WS, |p| p.add_backlog_item(BacklogKind::Bug, title, "", NOW).map_err(String::from)).unwrap()
}

#[test]
fn reading_creates_no_file() {
    let dir = temp_dir("read");
    let state = ProjectState::default();
    assert_eq!(state.get(&dir, WS).unwrap(), Project::default());
    assert!(!dir.exists());
}

#[test]
fn a_project_survives_a_restart_in_its_envelope() {
    let dir = temp_dir("restart");
    let state = ProjectState::default();
    let updated = add_item(&state, &dir, "Crash");
    assert!(updated.changed);
    assert_eq!(updated.value, "crash");
    state.update(&dir, WS, |p| p.close_backlog_item("crash", NOW + 1).map_err(String::from)).unwrap();
    let saved = state.get(&dir, WS).unwrap();
    let raw = std::fs::read_to_string(dir.join("ws-1.json")).unwrap();
    assert!(raw.contains("\"schema_version\": 1") && raw.contains("\"data\""), "{raw}");

    let restarted = ProjectState::default();
    let loaded = restarted.get(&dir, WS).unwrap();
    assert_eq!(loaded, saved);
    assert_eq!(loaded.backlog[0].state, BacklogState::Closed);
    assert_eq!(loaded.history.len(), 2);
    assert_eq!(restarted.get(&dir, "ws-2").unwrap(), Project::default());
}

#[test]
fn a_file_without_envelope_is_read_as_version_zero() {
    let dir = temp_dir("legacy");
    std::fs::create_dir_all(&dir).unwrap();
    let legacy = r#"{"milestones":[{"id":"m1","title":"Beta"}],"updated_at":7}"#;
    std::fs::write(dir.join("ws-1.json"), legacy).unwrap();
    let project = ProjectState::default().get(&dir, WS).unwrap();
    assert_eq!((project.milestones[0].id.as_str(), project.updated_at), ("m1", 7));
    assert!(project.goals.is_empty());
}

#[test]
fn a_failed_or_empty_update_writes_nothing() {
    let dir = temp_dir("unchanged");
    let state = ProjectState::default();
    let failed = state.update(&dir, WS, |_| Err::<(), _>("no".to_string()));
    assert_eq!(failed.err().as_deref(), Some("no"));
    let untouched = state.update(&dir, WS, |_| Ok::<_, String>(1)).unwrap();
    assert!(!untouched.changed);
    assert!(!dir.exists());
    // Una modifica fallita a meta' non lascia tracce in memoria.
    let failed = state.update(&dir, WS, |p| {
        p.add_backlog_item(BacklogKind::Idea, "x", "", NOW).map_err(String::from)?;
        Err::<(), _>("dopo".to_string())
    });
    assert!(failed.is_err());
    assert_eq!(state.get(&dir, WS).unwrap(), Project::default());
}

#[test]
fn a_failed_save_keeps_the_previous_project() {
    let dir = temp_dir("save-fails");
    let state = ProjectState::default();
    add_item(&state, &dir, "Primo");
    // Al posto della cartella un file: il salvataggio fallisce.
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::write(&dir, "").unwrap();
    let failed =
        state.update(&dir, WS, |p| p.add_backlog_item(BacklogKind::Bug, "Secondo", "", NOW).map_err(String::from));
    assert!(failed.is_err());
    assert_eq!(state.get(&dir, WS).unwrap().backlog.len(), 1);
}

#[test]
fn forgetting_deletes_the_file_and_blocks_late_writers() {
    let dir = temp_dir("forget");
    let state = ProjectState::default();
    add_item(&state, &dir, "Crash");
    state
        .update(&dir, "ws-2", |p| p.add_backlog_item(BacklogKind::Bug, "Altro", "", NOW).map_err(String::from))
        .unwrap();
    let late = state.entry(&dir, WS).unwrap();
    state.forget(&dir, WS);
    assert!(!dir.join("ws-1.json").exists() && dir.join("ws-2.json").is_file());
    assert!(*lock(&late.forgotten));
    assert_eq!(state.get(&dir, WS).unwrap(), Project::default());
    // Un progetto mai salvato o un id non valido: nessun errore.
    state.forget(&dir, "ws-3");
    state.forget(&dir, "../x");
}

#[test]
fn an_id_that_would_leave_the_folder_is_rejected() {
    let dir = temp_dir("invalid");
    let state = ProjectState::default();
    for id in ["../ws", "", "a/b", "a.json"] {
        assert!(state.get(&dir, id).is_err(), "{id}");
    }
}

#[test]
fn proposal_ids_are_unique_within_the_same_millisecond() {
    let state = ProjectState::default();
    let first = state.next_id(PROPOSAL_ID_PREFIX, 5);
    assert_ne!(first, state.next_id(PROPOSAL_ID_PREFIX, 5));
    assert!(first.starts_with("pp-5-"));
}
