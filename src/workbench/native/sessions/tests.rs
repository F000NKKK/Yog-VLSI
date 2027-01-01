use super::*;
use crate::ui::workbench::BlueprintView;

fn bench(x: i32) -> BenchId {
    BenchId {
        dimension: "fixture".into(),
        x,
        y: 64,
        z: 0,
    }
}

fn identity(s: &Sessions, player: &str) -> u64 {
    s.open.get(player).map_or(0, |watcher| watcher.id)
}

fn authorized(s: &Sessions, player: &str, bench: &BenchId) -> bool {
    s.authorizes(player, bench, identity(s, player))
}

fn open(s: &mut Sessions, player: &str, bench: &BenchId) {
    s.begin_use(player);
    s.accepted_use(player, bench.clone());
    s.opened(player, INVENTORY_MENU, &bench.dimension);
    let id = identity(s, player);
    if id != 0 {
        assert!(s.bind(player, bench, id, id));
    }
}

#[test]
fn only_accepted_use_and_matching_open_authorize_the_target() {
    let a = bench(1);
    let b = bench(2);
    let mut s = Sessions::default();
    s.opened("alice", INVENTORY_MENU, "fixture");
    assert!(!authorized(&s, "alice", &a));
    s.accepted_use("alice", a.clone());
    assert!(!authorized(&s, "alice", &a));
    s.opened("alice", "minecraft:chest", "fixture");
    assert!(!authorized(&s, "alice", &a));
    s.accepted_use("alice", a.clone());
    s.opened("alice", INVENTORY_MENU, "other");
    assert!(!authorized(&s, "alice", &a));
    open(&mut s, "alice", &a);
    assert!(authorized(&s, "alice", &a));
    assert!(!authorized(&s, "alice", &b));
    assert!(!authorized(&s, "bob", &a));
}

#[test]
fn pending_expiry_cancel_and_old_menu_close_are_distinct() {
    let a = bench(1);
    let b = bench(2);
    let mut s = Sessions::default();
    s.accepted_use("alice", a.clone());
    s.expire_pending();
    s.opened("alice", INVENTORY_MENU, "fixture");
    assert!(!authorized(&s, "alice", &a));
    s.accepted_use("alice", a.clone());
    s.begin_use("alice");
    s.opened("alice", INVENTORY_MENU, "fixture");
    assert!(!authorized(&s, "alice", &a));
    open(&mut s, "alice", &a);
    s.accepted_use("alice", b.clone());
    s.closed("alice"); // openMenu closes the old menu before Open Post
    assert!(!authorized(&s, "alice", &a));
    s.opened("alice", INVENTORY_MENU, "fixture");
    assert!(authorized(&s, "alice", &b));
    s.closed("alice");
    assert!(!authorized(&s, "alice", &b));
}

#[test]
fn removing_a_bench_or_leaving_cannot_revoke_another_session() {
    let a = bench(1);
    let b = bench(2);
    let mut s = Sessions::default();
    open(&mut s, "alice", &a);
    open(&mut s, "bob", &b);
    s.accepted_use("carol", a.clone());
    s.invalidate(&a);
    assert!(!authorized(&s, "alice", &a));
    assert!(authorized(&s, "bob", &b));
    s.opened("carol", INVENTORY_MENU, "fixture");
    assert!(!authorized(&s, "carol", &a));
    let bob = identity(&s, "bob");
    s.close_if_current("bob", &a, bob);
    assert!(authorized(&s, "bob", &b));
    s.left("bob");
    assert!(!authorized(&s, "bob", &b));
    open(&mut s, "alice", &a);
    s.clear();
    assert!(s.watching().is_empty());
}

#[test]
fn state_updates_only_go_to_the_current_open_bench() {
    let a = bench(1);
    let b = bench(2);
    let mut s = Sessions::default();
    open(&mut s, "alice", &a);
    let state = BenchState {
        bench: a.clone(),
        session: identity(&s, "alice"),
        generation: identity(&s, "alice"),
        stored: [0; 6],
        blueprint: BlueprintView::None,
        chip_free: true,
    };
    assert!(s.changed("alice", &state));
    assert!(!s.changed("alice", &state));
    s.refresh("alice", &a, state.session);
    assert!(s.changed("alice", &state));
    open(&mut s, "alice", &b);
    assert!(!s.changed("alice", &state));
}

#[test]
fn checks_exact_block_dimension_and_vanilla_center_reach() {
    let a = bench(1);
    assert!(a.within_reach("fixture", (9.5, 64.5, 0.5)));
    assert!(!a.within_reach("fixture", (9.51, 64.5, 0.5)));
    assert!(!a.within_reach("other", (1.5, 64.5, 0.5)));
    assert!(!a.within_reach("fixture", (f64::NAN, 64.5, 0.5)));
    assert!(a.is_workbench(WORKBENCH_ID));
    assert!(a.is_workbench(&format!("{WORKBENCH_ID}[facing=north]")));
    assert!(!a.is_workbench(&format!("{WORKBENCH_ID}_part")));
}

#[test]
fn same_coordinates_are_not_same_session_after_reopen_or_replacement() {
    let a = bench(1);
    let mut s = Sessions::default();
    open(&mut s, "alice", &a);
    let old = identity(&s, "alice");
    assert_ne!(old, 0);
    let previous = BenchState {
        bench: a.clone(),
        session: old,
        generation: old,
        stored: [0; 6],
        blueprint: BlueprintView::None,
        chip_free: true,
    };
    assert!(s.changed("alice", &previous));
    s.invalidate(&a);
    open(&mut s, "alice", &a);
    let new = identity(&s, "alice");
    assert_ne!(old, new);
    assert!(!s.authorizes("alice", &a, old));
    assert!(s.authorizes("alice", &a, new));
    assert!(!s.changed("alice", &previous));
    s.close_if_current("alice", &a, old);
    assert!(s.authorizes("alice", &a, new));
    let current = BenchState {
        session: new,
        generation: new,
        ..previous
    };
    assert!(s.changed("alice", &current));
    s.refresh("alice", &a, old);
    assert!(!s.changed("alice", &current));
    s.clear();
    open(&mut s, "alice", &a);
    assert_ne!(identity(&s, "alice"), new);
}

#[test]
fn exhausted_generation_never_wraps_to_a_valid_identity() {
    let mut s = Sessions {
        next_id: u64::MAX,
        ..Default::default()
    };
    let a = bench(1);
    open(&mut s, "alice", &a);
    assert!(s.watching().is_empty());
}

#[test]
fn generation_binding_requires_live_watcher_and_exact_command_identity() {
    let a = bench(1);
    let b = bench(2);
    let mut s = Sessions::default();
    s.accepted_use("alice", a.clone());
    s.opened("alice", INVENTORY_MENU, &a.dimension);
    let id = identity(&s, "alice");
    assert!(!s.authorizes_command("alice", &a, id, 1));
    assert_eq!(
        s.watching(),
        vec![("alice".to_owned(), a.clone(), id, None)]
    );
    assert!(!s.bind("alice", &b, id, 1));
    assert!(!s.bind("bob", &a, id, 1));
    assert!(s.bind("alice", &a, id, u64::MAX));
    assert!(s.authorizes_command("alice", &a, id, u64::MAX));
    assert!(s.bind("alice", &a, id, 0));
    assert!(!s.bind("alice", &a, id, u64::MAX));
    assert!(s.bind("alice", &a, id, 0));
    assert!(!s.authorizes_command("alice", &a, id, u64::MAX));
    assert!(s.authorizes_command("alice", &a, id, 0));
    s.closed("alice");
    assert!(!s.bind("alice", &a, id, 1));
    open(&mut s, "alice", &a);
    assert!(!s.authorizes_command("alice", &a, id, 0));
}
