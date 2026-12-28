use super::*;

#[test]
fn watchers_send_only_their_current_opening_and_resend_after_reconnect() {
    let alu = AluId {
        dimension: String::new(),
        x: 0,
        y: 0,
        z: 0,
    };
    let board = Board::new(Tier::ALL[0]);
    let view = board.view(&alu);
    let mut watching = Watching::new(alu.clone());
    assert!(watching.frame(view.clone()).is_none());
    watching.watch(1);
    let first = watching.frame(view.clone()).unwrap();
    assert_eq!(
        first,
        BoardFrame {
            session: 1,
            view: view.clone()
        }
    );
    assert!(watching.frame(view.clone()).is_none());
    watching.watch(2);
    let second = watching.frame(view.clone()).unwrap();
    assert_eq!(
        second,
        BoardFrame {
            session: 2,
            view: view.clone()
        }
    );
    watching.last = None;
    assert_eq!(watching.frame(view.clone()).unwrap(), second);
    let other = Watching::new(AluId { x: 1, ..alu });
    assert_eq!(other.session, None);
    assert!(other.last.is_none());
}
