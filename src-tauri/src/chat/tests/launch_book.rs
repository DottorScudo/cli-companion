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
    book.record_prepared("tab-1", "agent-a");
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
    book.record_prepared("tab-1", "agent-a");
    book.record_prepared("tab-2", "agent-b");
    let mut drained = book.drain();
    drained.sort();
    assert_eq!(drained, [("tab-1".to_string(), "agent-a".to_string()), ("tab-2".to_string(), "agent-b".to_string())]);
    assert!(book.drain().is_empty());
    assert_eq!(book.take_staged("tab-3"), None);
}

#[test]
fn the_book_is_bounded() {
    let book = LaunchBook::default();
    for n in 0..1000 {
        book.record_prepared(&format!("tab-{n}"), "agent-a");
    }
    assert!(book.drain().len() <= 512);
}
