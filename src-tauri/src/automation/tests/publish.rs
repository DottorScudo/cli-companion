//! La pubblicazione delle viste: una revisione vecchia non si emette mai.

use super::*;

#[test]
fn a_stale_revision_is_not_emitted() {
    let (st, h) = (AutomationState::default(), FakeHost::with_delivery(DeliveryMode::Commit, false));
    queue(&st, &h, vec![spec("a", &[])]);
    let mut board = st.registry().boards["ws-1"].clone();
    let mut view = h.board_events.lock().unwrap().last().unwrap().clone();
    let emitted = h.board_events.lock().unwrap().len();
    for rev in [board.rev, board.rev - 1] {
        (board.rev, view.rev) = (rev, rev);
        let late = Effect::Publish(Box::new(board.clone()), Box::new(view.clone()));
        st.run(&h, |r| r.effects.push(late));
    }
    assert_eq!(h.board_events.lock().unwrap().len(), emitted);
}
