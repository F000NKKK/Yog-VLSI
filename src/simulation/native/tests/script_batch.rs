//! Exercise the real typed service boundary before enabling it in the runtime.
use super::*;
use yog_api::Schema;

mod resident;

const CELL_FIELDS: usize = 8;
const REPLY_HEADER: usize = 2;

#[derive(Schema)]
struct BatchRequest {
    size: i32,
    indices: Vec<i32>,
    state: Vec<i32>,
    has_ticked: bool,
    budget: i32,
}

fn request(vm: &RedstoneVM, budget: u32) -> Option<BatchRequest> {
    if vm.quiet || budget == 0 || !vm.nested.is_empty() || !vm.inventories.is_empty() {
        return None;
    }
    let indices = vm
        .active
        .iter()
        .map(|&i| i32::try_from(i).ok())
        .collect::<Option<Vec<_>>>()?;
    let mut state = Vec::with_capacity(indices.len().checked_mul(CELL_FIELDS)?);
    for &i in &vm.active {
        let c = vm.get(i);
        // The script static workspace accepts only codes 1..=17 and Port.
        if !matches!(
            c.block,
            BlockType::Solid
                | BlockType::Transparent
                | BlockType::RedstoneWire
                | BlockType::RedstoneTorch { .. }
                | BlockType::Repeater { .. }
                | BlockType::Comparator { .. }
                | BlockType::RedstoneLamp
                | BlockType::RedstoneBlock
                | BlockType::Lever { .. }
                | BlockType::Button { .. }
                | BlockType::PressurePlate { .. }
                | BlockType::Observer { .. }
                | BlockType::TargetBlock { .. }
                | BlockType::Source { .. }
                | BlockType::Slime
                | BlockType::Honey
                | BlockType::Immovable
                | BlockType::Port(_)
        ) {
            return None;
        }
        state.extend([
            i32::try_from(c.block.code()).ok()?,
            i32::from(c.power),
            i32::from(c.strong),
            i32::from(c.weak),
            i32::from(c.timer),
            i32::from(c.port_in),
            c.watched as i32,
            i32::from(c.points),
        ]);
    }
    Some(BatchRequest {
        size: i32::try_from(vm.size).ok()?,
        indices,
        state,
        has_ticked: vm.tick != 0,
        budget: i32::try_from(budget).ok()?,
    })
}

fn decode_cell(mut old: Cell, row: &[i32; CELL_FIELDS]) -> Option<Cell> {
    let code = u64::try_from(row[0]).ok()?;
    // Only the torch lit flag can mutate within a static batch.
    match old.block {
        BlockType::RedstoneTorch { attach, .. } => {
            let next = BlockType::RedstoneTorch {
                lit: code & (1 << 8) != 0,
                attach,
            };
            if next.code() != code {
                return None;
            }
            old.block = next;
        }
        block if block.code() == code => {}
        _ => return None,
    }
    let level = |n: i32| u8::try_from(n).ok().filter(|n| *n <= MAX_POWER);
    old.power = level(row[1])?;
    old.strong = level(row[2])?;
    old.weak = level(row[3])?;
    old.timer = u8::try_from(row[4]).ok()?;
    if i32::from(old.port_in) != row[5] {
        return None;
    }
    old.watched = row[6] as u32;
    old.points = u8::try_from(row[7]).ok().filter(|n| *n <= 63)?;
    Some(old)
}

fn apply(vm: &mut RedstoneVM, budget: u32, reply: &[i32]) -> Option<u32> {
    let rows = reply.get(REPLY_HEADER..)?;
    let steps = u32::try_from(reply[0])
        .ok()
        .filter(|n| *n > 0 && *n <= budget)?;
    let quiet = match reply[1] {
        0 if steps == budget => false,
        1 => true,
        _ => return None,
    };
    let (rows, rest) = rows.as_chunks::<CELL_FIELDS>();
    if !rest.is_empty() || rows.len() != vm.active.len() {
        return None;
    }
    let tick = vm.tick.checked_add(u64::from(steps))?;
    // Validate every row before touching a single cell.
    let cells = vm
        .active
        .iter()
        .zip(rows)
        .map(|(&i, row)| decode_cell(*vm.get(i), row))
        .collect::<Option<Vec<_>>>()?;
    let indices = vm.active.clone();
    for (i, cell) in indices.into_iter().zip(cells) {
        *vm.get_mut(i) = cell;
    }
    vm.tick = tick;
    vm.quiet = quiet;
    Some(steps)
}

fn board() -> RedstoneVM {
    let mut vm = RedstoneVM::new(8);
    vm.set_block(0, 0, 0, BlockType::Port(PortMode::Input));
    vm.set_block(1, 0, 0, repeater(4));
    for x in 2..6 {
        vm.set_block(x, 0, 0, BlockType::RedstoneWire);
    }
    vm.set_block(6, 0, 0, BlockType::Port(PortMode::Output));
    vm.set_block(3, 0, 1, TORCH);
    vm.set_block(
        3,
        0,
        2,
        BlockType::Observer {
            facing: Facing::North,
        },
    );
    vm.set_port_input(0, 0, 0, 15);
    vm
}

#[test]
fn rejects_partial_invalid_and_unsupported_replies_without_mutation() {
    let mut vm = board();
    let before = request(&vm, 32).unwrap();
    let mut bad = vec![32, 0];
    bad.extend(&before.state);
    *bad.last_mut().unwrap() = 100;
    assert!(apply(&mut vm, 32, &bad).is_none());
    assert_eq!(request(&vm, 32).unwrap().state, before.state);
    assert_eq!(vm.tick, 0);
    vm.set_block(0, 2, 0, BlockType::Alu);
    assert!(request(&vm, 32).is_none());
}

#[test]
#[ignore = "local Java service wire fixture"]
fn export_native_batch_request() {
    use yog_api::Message;
    let file = std::env::var_os("VLSI_BATCH_REQUEST").expect("VLSI_BATCH_REQUEST");
    std::fs::write(file, request(&board(), 32).unwrap().to_bytes()).unwrap();
}

#[test]
#[ignore = "requires actual generated Java reply bytes"]
fn read_generated_batch_reply() {
    use yog_api::Message;
    let file = std::env::var_os("VLSI_BATCH_REPLY").expect("VLSI_BATCH_REPLY");
    let bytes = std::fs::read(file).unwrap();
    let reply = Vec::<i32>::from_bytes(&bytes).expect("Java's typed array decodes as Rust");
    let mut native = board();
    let mut scripted = board();
    let expected_steps = native.settle(32);
    let steps = apply(&mut scripted, 32, &reply).expect("valid complete JVM reply");
    assert_eq!(steps, expected_steps);
    assert_eq!(scripted.tick, native.tick);
    assert_eq!(scripted.quiet, native.quiet);
    assert_same_state(&native, &scripted);
    // A provider can disappear at any point, including between server ticks.
    // Continue on the native path after the transferred state, with new inputs
    // and a topology edit, rather than assuming the reply is a complete VM.
    for (power, budget) in [(0, 1), (15, 2), (0, 32), (11, 8)] {
        native.set_port_input(0, 0, 0, power);
        scripted.set_port_input(0, 0, 0, power);
        assert_eq!(native.settle(budget), scripted.settle(budget));
        assert_same_state(&native, &scripted);
    }
    native.set_block(4, 0, 0, BlockType::Air);
    scripted.set_block(4, 0, 0, BlockType::Air);
    assert_eq!(native.settle(32), scripted.settle(32));
    assert_same_state(&native, &scripted);
}

fn assert_same_state(native: &RedstoneVM, scripted: &RedstoneVM) {
    assert_eq!(native.tick, scripted.tick);
    assert_eq!(native.quiet, scripted.quiet);
    assert_eq!(native.active, scripted.active);
    for &index in &native.active {
        let a = native.get(index);
        let b = scripted.get(index);
        assert_eq!(
            (
                a.block, a.power, a.strong, a.weak, a.timer, a.port_in, a.watched, a.points
            ),
            (
                b.block, b.power, b.strong, b.weak, b.timer, b.port_in, b.watched, b.points
            )
        );
    }
}
