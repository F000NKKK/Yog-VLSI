use super::super::{max_stack, BlockType, Cell, PortMode, RedstoneVM};

fn cell_words(cell: &Cell) -> Option<[i32; 8]> {
    let code = i32::try_from(cell.block.code()).ok()?;
    if !matches!(code % 256, 1..=23 | 25 | 26)
        || cell.power > 15
        || cell.strong > 15
        || cell.weak > 15
        || cell.port_in > 15
        || cell.points > 63
        || matches!(cell.block, BlockType::Dropper { .. }) && cell.timer > 1
    {
        return None;
    }
    Some([
        code,
        i32::from(cell.power),
        i32::from(cell.strong),
        i32::from(cell.weak),
        i32::from(cell.timer),
        i32::from(cell.port_in),
        cell.watched as i32,
        i32::from(cell.points),
    ])
}

pub(crate) fn supports_installed(vm: &RedstoneVM) -> bool {
    vm.tabulable().is_err()
        && vm.nested.is_empty()
        && vm.active.iter().any(|&index| {
            matches!(
                vm.get(index).block,
                BlockType::Piston { .. }
                    | BlockType::PistonHead { .. }
                    | BlockType::Container { .. }
                    | BlockType::Hopper { .. }
                    | BlockType::Dropper { .. }
            )
        })
}

pub(crate) fn inventory_checkpoint(vm: &RedstoneVM) -> Option<Vec<i32>> {
    if !vm.nested.is_empty() || vm.items.len() > u16::MAX as usize + 1 {
        return None;
    }
    let count = i32::try_from(vm.active.len()).ok()?;
    let slots: usize = vm.inventories.values().map(Vec::len).sum();
    let mut frame = vec![
        1,
        i32::from(vm.quiet),
        i32::from(vm.tick != 0),
        i32::try_from(vm.size).ok()?,
        count,
        i32::try_from(vm.items.len()).ok()?,
        i32::try_from(slots).ok()?,
        vm.rng as u32 as i32,
        (vm.rng >> 32) as i32,
    ];
    for &index in &vm.active {
        frame.push(i32::try_from(index).ok()?);
        frame.extend(cell_words(vm.get(index))?);
    }
    frame.extend(vm.items.iter().map(|item| i32::from(max_stack(item))));
    let mut written = 0;
    for &index in &vm.active {
        if let Some(inventory) = vm.inventories.get(&index) {
            for &(id, quantity) in inventory {
                if quantity > 0 && quantity > max_stack(vm.items.get(id as usize)?) {
                    return None;
                }
                frame.extend([i32::from(id), i32::from(quantity)]);
                written += 1;
            }
        }
    }
    (written == slots).then_some(frame)
}

pub(super) fn input_ports(vm: &RedstoneVM) -> impl Iterator<Item = (u32, u8)> + '_ {
    vm.active.iter().filter_map(|&index| {
        let c = vm.get(index);
        matches!(
            c.block,
            BlockType::Port(PortMode::Input | PortMode::Bidirectional)
        )
        .then_some((index, c.port_in))
    })
}

pub(super) fn output_ports(vm: &RedstoneVM) -> impl Iterator<Item = (u32, u8)> + '_ {
    vm.active.iter().filter_map(|&index| {
        let c = vm.get(index);
        c.is_output_port().then_some((index, c.power))
    })
}

/// The requests here have already been built from owned, sorted input ports.
/// No remote result is imported into the native VM.
pub(super) fn native_advance(vm: &mut RedstoneVM, updates: &[i32], budget: u32) -> Vec<i32> {
    for &[index, power] in updates.as_chunks::<2>().0 {
        let (x, y, z) = vm.pos(index as u32);
        vm.set_port_input(x, y, z, power as u8);
    }
    let steps = vm.settle(budget);
    let mut result = vec![steps as i32, i32::from(vm.quiet)];
    for (index, power) in output_ports(vm) {
        result.extend([index as i32, i32::from(power)]);
    }
    result
}
