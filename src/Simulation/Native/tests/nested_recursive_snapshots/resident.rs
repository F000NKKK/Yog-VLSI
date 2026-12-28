use super::*;
use crate::vm::resident::{Journal, replay_journal, test_transport::Process, transport::Session};
use yog_api::Schema;

#[derive(Schema)]
struct OpenRequest {
    owner: String,
    token: String,
    size: i32,
    indices: Vec<i32>,
    state: Vec<i32>,
    alus: Vec<i32>,
    routes: Vec<i32>,
    children: Vec<i32>,
    checkpoint: Vec<i32>,
}

#[derive(Schema)]
struct AdvanceRequest {
    owner: String,
    token: String,
    epoch: String,
    updates: Vec<i32>,
    budget: i32,
    new_tick: bool,
}

fn words(bytes: &[u8]) -> Vec<i32> {
    let (words, tail) = bytes.as_chunks::<4>();
    assert!(tail.is_empty());
    words.iter().map(|&word| i32::from_le_bytes(word)).collect()
}

fn request(vm: &mut RedstoneVM, case: u32) -> OpenRequest {
    let mut state = Vec::new();
    cell_state(&mut state, vm);
    let (alus, routes, children) = definitions(vm);
    let actual = crate::vm::resident::NestedDefinition::capture(vm).expect("native fixed topology");
    assert_eq!(actual.size, vm.size as i32);
    assert_eq!(
        actual.indices,
        vm.active.iter().map(|&i| i as i32).collect::<Vec<_>>()
    );
    assert_eq!(actual.state, words(&state));
    assert_eq!(
        actual.alus,
        alus.iter().map(|&i| i as i32).collect::<Vec<_>>()
    );
    assert_eq!(actual.routes, words(&routes));
    assert_eq!(actual.children, words(&children));
    OpenRequest {
        owner: format!("nested-{case}"),
        token: uuid::Uuid::new_v4().to_string(),
        size: vm.size as i32,
        indices: vm.active.iter().map(|&i| i as i32).collect(),
        state: words(&state),
        alus: alus.into_iter().map(|i| i as i32).collect(),
        routes: words(&routes),
        children: words(&children),
        checkpoint: Vec::new(),
    }
}

fn open(process: &mut Process, request: &OpenRequest) -> Session {
    let epoch: String = process.call(12, request).expect("typed open");
    assert!(!epoch.is_empty(), "nested lease rejected");
    Session {
        owner: request.owner.clone(),
        token: request.token.clone(),
        epoch,
    }
}

fn advance(session: &Session, updates: Vec<i32>, budget: u32, new_tick: bool) -> AdvanceRequest {
    AdvanceRequest {
        owner: session.owner.clone(),
        token: session.token.clone(),
        epoch: session.epoch.clone(),
        updates,
        budget: budget as i32,
        new_tick,
    }
}

fn snapshot(process: &mut Process, session: &Session) -> Vec<i32> {
    process
        .call(14, &session.request())
        .expect("typed checkpoint")
}

fn native_projection(vm: &mut RedstoneVM, request: &AdvanceRequest) -> Vec<i32> {
    if request.new_tick {
        vm.new_tick();
    }
    for &[index, power] in request.updates.as_chunks::<2>().0 {
        let (x, y, z) = vm.pos(index as u32);
        vm.set_port_input(x, y, z, power as u8);
    }
    let steps = vm.settle(request.budget as u32);
    let mut projection = vec![steps as i32, i32::from(vm.quiet)];
    for &index in &vm.active {
        let cell = vm.get(index);
        if cell.is_output_port() {
            projection.extend([index as i32, i32::from(cell.power)]);
        }
    }
    projection
}

fn assert_root(vm: &RedstoneVM, checkpoint: &[i32]) -> usize {
    assert_eq!(&checkpoint[..3], &[1, 1, vm.size as i32]);
    assert_eq!((checkpoint[3] != 0 || checkpoint[4] != 0), vm.tick != 0);
    assert_eq!(checkpoint[5], i32::from(vm.quiet));
    let count = checkpoint[6] as usize;
    assert_eq!(count, vm.active.len());
    for (&index, &native) in checkpoint[7..7 + count].iter().zip(&vm.active) {
        assert_eq!(index, native as i32);
    }
    assert_eq!(checkpoint[7 + count], count as i32 * 8);
    let mut expected = Vec::new();
    cell_state(&mut expected, vm);
    assert_eq!(&checkpoint[8 + count..8 + count * 9], words(&expected));
    count * 8
}

pub(crate) fn assert_native_anchor(anchor: &mut RedstoneVM, reference: &mut RedstoneVM) -> usize {
    assert_eq!(anchor.tick, reference.tick);
    assert_eq!(anchor.quiet, reference.quiet);
    assert_eq!(anchor.alu_changes, reference.alu_changes);
    assert_eq!(anchor.dirty, reference.dirty);
    assert_eq!(anchor.unstable, reference.unstable);
    assert_eq!(anchor.dirty_readers, reference.dirty_readers);
    let mut actual = Vec::new();
    let mut expected = Vec::new();
    cell_state(&mut actual, anchor);
    cell_state(&mut expected, reference);
    assert_eq!(actual, expected);
    actual.clear();
    expected.clear();
    inspect_tree(&mut actual, anchor);
    inspect_tree(&mut expected, reference);
    assert_eq!(actual, expected);
    actual.len() / 4
}

fn reopen(
    process: &mut Process,
    request: &mut OpenRequest,
    stale: &Session,
    checkpoint: Vec<i32>,
) -> Session {
    request.token = uuid::Uuid::new_v4().to_string();
    request.checkpoint = checkpoint.clone();
    let lease = open(process, request);
    assert!(snapshot(process, stale).is_empty());
    assert_eq!(process.call::<_, bool>(4, &stale.close()), Some(false));
    assert_eq!(snapshot(process, &lease), checkpoint);
    assert!(
        process
            .call::<_, Vec<i32>>(13, &advance(stale, Vec::new(), 0, true))
            .unwrap()
            .is_empty()
    );
    assert_eq!(snapshot(process, &lease), checkpoint);
    lease
}

#[test]
#[ignore = "local generated JVM typed nested service lifecycle"]
fn fixed_nested_leases_restore_and_isolate() {
    let mut process = Process::start();
    let mut reopened = 0;
    let mut lost = 0;
    let mut fields = 0;
    let mut journals = 0;
    let mut journal_fields = 0;
    let mut zero_ticks = 0;
    for case in 0..60 {
        let mut vm = board(case);
        let mut open_request = request(&mut vm, case);
        let mut lease = open(&mut process, &open_request);
        let initial = snapshot(&mut process, &lease);
        let mut anchor = vm.clone();
        let mut journal = Journal::new(initial.len() as u64, 32);
        open_request.token = uuid::Uuid::new_v4().to_string();
        assert!(
            process
                .call::<_, String>(12, &open_request)
                .unwrap()
                .is_empty()
        );
        assert_eq!(snapshot(&mut process, &lease), initial);
        assert_eq!(process.call::<_, bool>(4, &lease.close()), Some(true));
        open_request.checkpoint = initial[..initial.len() - 1].to_vec();
        assert!(
            process
                .call::<_, String>(12, &open_request)
                .unwrap()
                .is_empty()
        );
        open_request.checkpoint = initial;
        process.discard_next = true;
        assert!(process.call::<_, String>(12, &open_request).is_none());
        let uncertain = Session {
            owner: open_request.owner.clone(),
            token: open_request.token.clone(),
            epoch: String::new(),
        };
        assert_eq!(process.call::<_, bool>(4, &uncertain.close()), Some(true));
        open_request.token = uuid::Uuid::new_v4().to_string();
        lease = open(&mut process, &open_request);
        let inputs: Vec<_> = vm
            .active
            .iter()
            .copied()
            .filter(|&i| matches!(vm.get(i).block, BlockType::Port(PortMode::Input)))
            .collect();
        for batch in 0..60 {
            let previous = snapshot(&mut process, &lease);
            let mut updates = Vec::new();
            if batch % 3 == 0 {
                for (p, &index) in inputs.iter().enumerate() {
                    let power = match (batch / 3 + p as u32 + case) % 5 {
                        0..=1 => 15,
                        2 => 6,
                        _ => 0,
                    };
                    updates.extend([index as i32, power]);
                }
            }
            let budget = BUDGETS[(batch as usize + case as usize) % BUDGETS.len()];
            let new_tick = batch % (1 + case % 4) == 0;
            if batch % 11 == 2 {
                let mut invalid = updates.clone();
                invalid.extend([i32::MAX, 1]);
                let bad = advance(&lease, invalid, budget, true);
                assert!(process.call::<_, Vec<i32>>(13, &bad).unwrap().is_empty());
                assert_eq!(snapshot(&mut process, &lease), previous);
                assert!(
                    process
                        .call::<_, Vec<i32>>(11, &lease.request())
                        .unwrap()
                        .is_empty()
                );
            }
            if batch % 17 == 4 {
                let stale = lease.clone();
                process.reload();
                assert!(replay_journal(&mut journal, &mut anchor).ys_Matched());
                journal_fields += assert_native_anchor(&mut anchor, &mut vm);
                journals += 1;
                lease = reopen(&mut process, &mut open_request, &stale, previous.clone());
                assert_ne!(lease.epoch, stale.epoch);
                reopened += 1;
            }
            let mut frame = advance(&lease, updates, budget, new_tick);
            if batch % 19 == 7 {
                // Response lost after the real provider applied the batch.
                // Never re-run it on that lease. Reopen confirmed checkpoint,
                // then execute the unconfirmed batch once on a fresh lease.
                process.discard_next = true;
                assert!(process.call::<_, Vec<i32>>(13, &frame).is_none());
                assert!(replay_journal(&mut journal, &mut anchor).ys_Matched());
                journal_fields += assert_native_anchor(&mut anchor, &mut vm);
                journals += 1;
                let stale = lease.clone();
                assert_eq!(process.call::<_, bool>(4, &stale.close()), Some(true));
                lease = reopen(&mut process, &mut open_request, &stale, previous);
                frame.owner = lease.owner.clone();
                frame.token = lease.token.clone();
                frame.epoch = lease.epoch.clone();
                lost += 1;
            }
            let expected = native_projection(&mut vm, &frame);
            let reply = process.call::<_, Vec<i32>>(13, &frame).unwrap();
            assert_eq!(reply, expected, "case {case}, batch {batch}");
            if new_tick && budget == 0 {
                zero_ticks += 1;
            }
            journal.ys_Record(frame.updates, budget, new_tick, reply);
            let checkpoint = snapshot(&mut process, &lease);
            fields += assert_root(&vm, &checkpoint);
            if journal.ys_Due() {
                assert!(replay_journal(&mut journal, &mut anchor).ys_Matched());
                journal_fields += assert_native_anchor(&mut anchor, &mut vm);
                journal.ys_ResetLimit(checkpoint.len() as u64);
                journals += 1;
            }
        }
        assert!(replay_journal(&mut journal, &mut anchor).ys_Matched());
        journal_fields += assert_native_anchor(&mut anchor, &mut vm);
        journals += 1;
        assert_eq!(process.call::<_, bool>(4, &lease.close()), Some(true));
        assert!(snapshot(&mut process, &lease).is_empty());
    }
    assert!(zero_ticks > 0);
    assert_eq!(reopened, 240);
    assert_eq!(lost, 180);
    process.finish();
    eprintln!(
        "60 nested leases, 3600 typed native comparisons, {reopened} provider reloads, {lost} once-only lost replies, {fields} exact parent cell fields; {journals} authoritative journal replays, {journal_fields} exact recursive fields, {zero_ticks} zero-budget server-tick resets"
    );
}
