use crate::chat::launch_book::LaunchBook;

#[test]
fn a_staged_launch_is_taken_once() {
    let book = LaunchBook::default();
    book.stage("tab-1", "agent-a");
    assert_eq!(book.take_staged("tab-1").as_deref(), Some("agent-a"));
    assert_eq!(book.take_staged("tab-1"), None);
}

#[test]
fn staging_again_replaces_the_agent() {
    let book = LaunchBook::default();
    book.stage("tab-1", "agent-a");
    book.stage("tab-1", "agent-b");
    assert_eq!(book.take_staged("tab-1").as_deref(), Some("agent-b"));
}

#[test]
fn a_prepared_tab_remembers_its_agent_until_it_is_forgotten() {
    let book = LaunchBook::default();
    assert_eq!(book.prepared_by("tab-1"), None);
    book.record_prepared("tab-1", "agent-a", 1);
    assert_eq!(book.prepared_by("tab-1").as_deref(), Some("agent-a"));
    assert_eq!(book.forget("tab-1").as_deref(), Some("agent-a"));
    assert_eq!(book.prepared_by("tab-1"), None);
    assert_eq!(book.forget("tab-1"), None);
}

#[test]
fn forgetting_a_tab_also_drops_its_staged_launch() {
    let book = LaunchBook::default();
    book.stage("tab-1", "agent-a");
    assert_eq!(book.forget("tab-1"), None);
    assert_eq!(book.take_staged("tab-1"), None);
}

#[test]
fn draining_returns_every_prepared_tab_and_empties_the_book() {
    let book = LaunchBook::default();
    book.stage("tab-3", "agent-a");
    book.record_prepared("tab-1", "agent-a", 1);
    book.record_prepared("tab-2", "agent-b", 2);
    let mut drained = book.drain();
    drained.sort();
    assert_eq!(drained, [("tab-1".to_string(), "agent-a".to_string()), ("tab-2".to_string(), "agent-b".to_string())]);
    assert!(book.drain().is_empty());
    assert_eq!(book.take_staged("tab-3"), None);
}

#[test]
fn the_book_is_bounded() {
    let book = LaunchBook::default();
    for n in 0..1000u32 {
        book.record_prepared(&format!("tab-{n}"), "agent-a", n);
    }
    assert!(book.drain().len() <= 512);
}

#[test]
fn a_full_book_evicts_only_the_oldest_entry() {
    let book = LaunchBook::default();
    for n in 0..513u32 {
        book.record_prepared(&format!("tab-{n}"), "agent-a", n);
    }
    assert_eq!(book.prepared_by("tab-0"), None);
    assert_eq!(book.prepared_by("tab-1").as_deref(), Some("agent-a"));
    assert_eq!(book.prepared_by("tab-512").as_deref(), Some("agent-a"));
    assert_eq!(book.drain().len(), 512);
}

#[test]
fn a_full_staged_list_evicts_only_the_oldest_request() {
    let book = LaunchBook::default();
    for n in 0..513 {
        book.stage(&format!("tab-{n}"), "agent-a");
    }
    assert_eq!(book.take_staged("tab-0"), None);
    assert_eq!(book.take_staged("tab-1").as_deref(), Some("agent-a"));
    assert_eq!(book.take_staged("tab-512").as_deref(), Some("agent-a"));
}

#[test]
fn replacing_an_entry_does_not_evict_anything() {
    let book = LaunchBook::default();
    for n in 0..512u32 {
        book.record_prepared(&format!("tab-{n}"), "agent-a", n);
    }
    book.record_prepared("tab-0", "agent-b", 900);
    assert_eq!(book.prepared_by("tab-0").as_deref(), Some("agent-b"));
    assert_eq!(book.drain().len(), 512);
}

#[test]
fn a_closing_terminal_does_not_release_the_tab_reopened_by_another_session() {
    let book = LaunchBook::default();
    book.record_prepared("tab-1", "agent-a", 1);
    // Il tab viene riaperto: la nuova sessione sostituisce la preparazione.
    book.record_prepared("tab-1", "agent-a", 2);
    assert_eq!(book.forget_owned_by("tab-1", 1), None);
    assert_eq!(book.prepared_by("tab-1").as_deref(), Some("agent-a"));
    assert_eq!(book.forget_owned_by("tab-1", 2).as_deref(), Some("agent-a"));
    assert_eq!(book.prepared_by("tab-1"), None);
}

#[test]
fn unstaging_drops_the_request_but_not_the_preparation() {
    let book = LaunchBook::default();
    book.stage("tab-1", "agent-a");
    book.record_prepared("tab-1", "agent-a", 1);
    book.unstage("tab-1");
    assert_eq!(book.take_staged("tab-1"), None);
    assert_eq!(book.prepared_by("tab-1").as_deref(), Some("agent-a"));
}

#[test]
fn a_refusal_is_kept_until_the_owner_ends_or_the_tab_is_prepared_or_staged_again() {
    let book = LaunchBook::default();
    assert_eq!(book.refusal("tab-1"), None);
    book.refuse("tab-1", 1, "motivo".to_string());
    assert_eq!(book.refusal("tab-1").as_deref(), Some("motivo"));
    // Un altro terminale che finisce non lo tocca; quello che l'ha causato si'.
    assert_eq!(book.forget_owned_by("tab-1", 2), None);
    assert_eq!(book.refusal("tab-1").as_deref(), Some("motivo"));
    assert_eq!(book.forget_owned_by("tab-1", 1), None);
    assert_eq!(book.refusal("tab-1"), None);
    book.refuse("tab-1", 1, "motivo".to_string());
    book.record_prepared("tab-1", "agent-a", 2);
    assert_eq!(book.refusal("tab-1"), None);
    book.refuse("tab-1", 2, "motivo".to_string());
    book.stage("tab-1", "agent-a");
    assert_eq!(book.refusal("tab-1"), None);
}

#[test]
fn draining_also_forgets_the_refusals() {
    let book = LaunchBook::default();
    book.refuse("tab-1", 1, "motivo".to_string());
    assert!(book.drain().is_empty());
    assert_eq!(book.refusal("tab-1"), None);
}
