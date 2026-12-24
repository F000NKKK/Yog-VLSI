//! Typed service lifecycle and lossless native fallback before activation.
mod inventory;
mod motion;
mod owner;
mod transport;

use super::*;
use owner::Owner;
use std::cell::RefCell;
use std::rc::Rc;
use transport::{OpenRequest, Transport};

fn open_request(vm: &RedstoneVM, owner: &str, token: &str) -> OpenRequest {
    let initial = request(vm, 1).expect("supported dirty snapshot");
    OpenRequest {
        owner: owner.to_owned(),
        token: token.to_owned(),
        size: initial.size,
        indices: initial.indices,
        state: initial.state,
        has_ticked: initial.has_ticked,
    }
}

fn checkpoint(vm: &RedstoneVM) -> Vec<i32> {
    let mut snapshot = vec![i32::from(vm.quiet), i32::from(vm.tick != 0)];
    for &index in &vm.active {
        let c = vm.get(index);
        snapshot.extend([
            i32::try_from(c.block.code()).expect("static code"),
            i32::from(c.power),
            i32::from(c.strong),
            i32::from(c.weak),
            i32::from(c.timer),
            i32::from(c.port_in),
            c.watched as i32,
            i32::from(c.points),
        ]);
    }
    snapshot
}

fn native_advance(vm: &mut RedstoneVM, updates: &[i32], budget: i32) -> Vec<i32> {
    for pair in updates.as_chunks::<2>().0 {
        let (x, y, z) = vm.pos(u32::try_from(pair[0]).expect("validated index"));
        vm.set_port_input(x, y, z, u8::try_from(pair[1]).expect("validated power"));
    }
    let steps = vm.settle(u32::try_from(budget).expect("validated budget"));
    let mut projection = vec![steps as i32, i32::from(vm.quiet)];
    for &index in &vm.active {
        let c = vm.get(index);
        if c.is_output_port() {
            projection.extend([index as i32, i32::from(c.power)]);
        }
    }
    projection
}

type LocalOwner = Owner<transport::Process>;
type LocalTransport = Rc<RefCell<transport::Process>>;

fn exercise(transport: &LocalTransport, a: &mut LocalOwner, b: &mut LocalOwner) -> RedstoneVM {
    let mut native_a = board();
    let mut native_b = board();
    for (power, budget) in [(0, 1), (15, 2), (0, 32), (11, 0), (11, 8)] {
        assert_eq!(
            a.advance(&[0, power], budget),
            native_advance(&mut native_a, &[0, power], budget)
        );
        assert_eq!(
            b.advance(&[0, 15 - power], budget),
            native_advance(&mut native_b, &[0, 15 - power], budget)
        );
    }
    assert!(a.checkpoint());
    assert!(b.checkpoint());
    assert!(
        transport
            .borrow_mut()
            .advance(&a.session.advance(vec![0, 15, 6, 1], 32))
            .unwrap()
            .is_empty()
    );
    assert_eq!(a.advance(&[], 0), native_advance(&mut native_a, &[], 0));
    native_a
}

fn lost_reply(transport: &LocalTransport, a: &mut LocalOwner, mut native: RedstoneVM) {
    // Several confirmed requests stay in the journal after the checkpoint.
    for (power, budget) in [(0, 1), (11, 2)] {
        assert_eq!(
            a.advance(&[0, power], budget),
            native_advance(&mut native, &[0, power], budget)
        );
    }
    // The provider applies this one, then its acknowledgement is lost. No
    // remote retry: the full native checkpoint + confirmed journal + the
    // pending request recover the exact dirty/timer state and clock.
    transport.borrow_mut().discard_next = true;
    assert_eq!(
        a.advance(&[0, 15], 2),
        native_advance(&mut native, &[0, 15], 2)
    );
    assert_same_state(&native, a.native());
    assert_eq!(
        a.advance(&[0, 0], 32),
        native_advance(&mut native, &[0, 0], 32)
    );
    assert_same_state(&native, a.native());
}

fn close_and_lost_open(transport: &LocalTransport, b: &mut LocalOwner) -> LocalOwner {
    let stale = b.session.clone();
    b.close();
    let mut c = Owner::open_for(transport.clone(), board(), stale.owner.clone()).unwrap();
    assert!(!transport.borrow_mut().close(&stale.close()).unwrap());
    assert!(
        transport
            .borrow_mut()
            .snapshot(&stale.request())
            .unwrap()
            .is_empty()
    );
    assert!(c.checkpoint());

    // A lost successful open response must not strand the owner. Cleanup
    // knows the token before the request, without knowing the provider epoch.
    let owner = uuid::Uuid::new_v4().to_string();
    transport.borrow_mut().discard_next = true;
    assert!(Owner::open_for(transport.clone(), board(), owner.clone()).is_none());
    let d = Owner::open_for(transport.clone(), board(), owner).unwrap();
    let dropped = d.session.clone();
    drop(d);
    assert!(
        transport
            .borrow_mut()
            .snapshot(&dropped.request())
            .unwrap()
            .is_empty()
    );
    c
}

fn reload_and_drop(transport: &LocalTransport, c: &mut LocalOwner) {
    let stale = c.session.clone();
    let mut native = board();
    assert_eq!(
        c.advance(&[0, 11], 2),
        native_advance(&mut native, &[0, 11], 2)
    );
    transport.borrow_mut().reload();
    assert!(
        transport
            .borrow_mut()
            .snapshot(&stale.request())
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        c.advance(&[0, 0], 1),
        native_advance(&mut native, &[0, 0], 1)
    );
    assert_same_state(&native, c.native());
    let mut replacement = Owner::open_for(transport.clone(), board(), stale.owner.clone()).unwrap();
    assert_ne!(replacement.session.epoch, stale.epoch);
    assert!(!transport.borrow_mut().close(&stale.close()).unwrap());
    let mut wrong_epoch = replacement.session.clone();
    wrong_epoch.epoch = stale.epoch;
    assert!(
        transport
            .borrow_mut()
            .snapshot(&wrong_epoch.request())
            .unwrap()
            .is_empty()
    );
    assert!(replacement.checkpoint());
    replacement.close();
    assert!(
        transport
            .borrow_mut()
            .snapshot(&replacement.session.request())
            .unwrap()
            .is_empty()
    );
}

#[test]
#[ignore = "local generated JVM typed resident service process"]
fn resident_service_lifecycle_and_fallback() {
    // GameBus is the actual typed call_export adapter, type checked here.
    // The local process uses the same schemas but cannot invoke JNI.
    let _game_bus = transport::GameBus;
    let transport = Rc::new(RefCell::new(transport::Process::start()));
    {
        let mut a = Owner::open(transport.clone(), board()).unwrap();
        let mut b = Owner::open(transport.clone(), board()).unwrap();
        let native = exercise(&transport, &mut a, &mut b);
        lost_reply(&transport, &mut a, native);
        let mut c = close_and_lost_open(&transport, &mut b);
        reload_and_drop(&transport, &mut c);
    }
    Rc::try_unwrap(transport)
        .ok()
        .unwrap()
        .into_inner()
        .finish();
}
