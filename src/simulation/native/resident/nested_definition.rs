use std::collections::BTreeSet;

use super::super::{BlockType, Cell, FACES, NestedAlu, NestedChip, NestedPin, RedstoneVM};

/// Detached initial topology of a fixed recursive native VM. The same
/// representation is handed to the JVM, never used in its per-cell steps.
pub(crate) struct NestedDefinition {
    pub size: i32,
    pub indices: Vec<i32>,
    pub state: Vec<i32>,
    pub alus: Vec<i32>,
    pub routes: Vec<i32>,
    pub children: Vec<i32>,
}

impl NestedDefinition {
    pub(crate) fn capture(vm: &RedstoneVM) -> Option<Self> {
        if vm.nested.is_empty() || vm.tick != 0 || vm.quiet {
            return None;
        }
        Self::capture_board(vm)
    }

    fn capture_board(vm: &RedstoneVM) -> Option<Self> {
        let nested = !vm.nested.is_empty();
        if !vm.inventories.is_empty()
            || (nested && (vm.tick != 0 || vm.quiet))
            || vm.active.len() > i32::MAX as usize / 14
        {
            return None;
        }
        let mut definition = Self {
            size: i32::try_from(vm.size).ok()?,
            indices: Vec::with_capacity(vm.active.len()),
            state: Vec::with_capacity(vm.active.len() * 8),
            alus: Vec::new(),
            routes: Vec::new(),
            children: Vec::new(),
        };
        for &index in &vm.active {
            let cell = vm.get(index);
            let block = i32::try_from(cell.block.code()).ok()?;
            if !matches!(block % 256, 1..=17 | 23) && !(nested && matches!(block % 256, 24..=27)) {
                return None;
            }
            definition.indices.push(i32::try_from(index).ok()?);
            definition.state.extend(Self::cell_state(cell)?);
            if cell.block == BlockType::Alu {
                definition.alus.push(index as i32);
            }
        }
        if definition.alus.len() != vm.nested.len() {
            return None;
        }
        if nested {
            definition.capture_links(vm)?;
        }
        Some(definition)
    }

    pub(super) fn cell_state(cell: &Cell) -> Option<[i32; 8]> {
        if cell.power > 15
            || cell.strong > 15
            || cell.weak > 15
            || cell.port_in > 15
            || cell.points > 63
        {
            return None;
        }
        Some([
            i32::try_from(cell.block.code()).ok()?,
            i32::from(cell.power),
            i32::from(cell.strong),
            i32::from(cell.weak),
            i32::from(cell.timer),
            i32::from(cell.port_in),
            cell.watched as i32,
            i32::from(cell.points),
        ])
    }

    fn capture_links(&mut self, vm: &RedstoneVM) -> Option<()> {
        let count = vm.nested.values().try_fold(0i32, |n, alu| {
            n.checked_add(i32::try_from(alu.chips.len()).ok()?)
        })?;
        self.children.push(count);
        for &owner in &self.alus {
            let alu = vm.nested.get(&(owner as u32))?;
            if alu.primed
                || alu.stable
                || alu.last.is_some()
                || !alu.drives.is_empty()
                || alu.pending.iter().any(|&pending| !pending)
            {
                return None;
            }
            let mut slots = BTreeSet::new();
            if alu.chips.iter().any(|child| !slots.insert(child.slot)) {
                return None;
            }
            for (source, sink) in &alu.wires {
                self.routes.push(owner);
                self.routes.extend(Self::pin(alu, source, true)?);
                self.routes.extend(Self::pin(alu, sink, false)?);
            }
            for child in &alu.chips {
                Self::capture_child(&mut self.children, owner, child)?;
            }
        }
        Some(())
    }

    fn pin(alu: &NestedAlu, pin: &NestedPin, source: bool) -> Option<[i32; 3]> {
        match pin {
            NestedPin::In(face) if source && usize::from(*face) < FACES => {
                Some([0, i32::from(*face), 0])
            }
            NestedPin::Out(face) if !source && usize::from(*face) < FACES => {
                Some([0, i32::from(*face), 0])
            }
            NestedPin::Bus { side, channel } if usize::from(*side) < FACES => {
                Some([1, i32::from(*side), i32::from(*channel)])
            }
            NestedPin::Chip { slot, label } => {
                let child = alu.chips.iter().position(|c| c.slot == *slot)?;
                let port = alu.chips[child]
                    .ports
                    .iter()
                    .filter(|p| {
                        if source {
                            p.mode.outputs()
                        } else {
                            p.mode.inputs()
                        }
                    })
                    .position(|p| p.label == *label)?;
                Some([2, i32::try_from(child).ok()?, i32::try_from(port).ok()?])
            }
            _ => None,
        }
    }

    fn capture_child(frame: &mut Vec<i32>, owner: i32, child: &NestedChip) -> Option<()> {
        if child.left != child.budget || child.settled_on.sample().is_some() {
            return None;
        }
        let vm = child.sim.resident_vm()?;
        let definition = Self::capture_board(vm)?;
        let mut inputs = Vec::new();
        let mut outputs = Vec::new();
        let mut input_labels = BTreeSet::new();
        let mut output_labels = BTreeSet::new();
        let mut input_cells = BTreeSet::new();
        let mut output_cells = BTreeSet::new();
        for port in &child.ports {
            if !vm.in_bounds(port.x as i32, port.y as i32, port.z as i32) {
                return None;
            }
            let index = i32::try_from(vm.idx(port.x, port.y, port.z)).ok()?;
            let BlockType::Port(actual) = vm.get(index as u32).block else {
                return None;
            };
            if port.mode.inputs() {
                if !actual.inputs()
                    || !input_labels.insert(&port.label)
                    || !input_cells.insert(index)
                {
                    return None;
                }
                inputs.push(index);
            }
            if port.mode.outputs() {
                if !actual.outputs()
                    || !output_labels.insert(&port.label)
                    || !output_cells.insert(index)
                {
                    return None;
                }
                outputs.push(index);
            }
        }
        frame.extend([
            owner,
            i32::try_from(child.budget).ok()?,
            definition.size,
            i32::try_from(definition.indices.len()).ok()?,
            i32::try_from(inputs.len()).ok()?,
            i32::try_from(outputs.len()).ok()?,
            i32::from(vm.tick != 0),
            i32::from(vm.quiet),
            i32::try_from(definition.alus.len()).ok()?,
            i32::try_from(definition.routes.len()).ok()?,
            i32::try_from(definition.children.len()).ok()?,
        ]);
        frame.extend(definition.indices);
        frame.extend(definition.state);
        frame.extend(inputs);
        frame.extend(outputs);
        frame.extend(definition.alus);
        frame.extend(definition.routes);
        frame.extend(definition.children);
        Some(())
    }
}
