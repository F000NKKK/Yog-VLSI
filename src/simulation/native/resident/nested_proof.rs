use std::collections::BTreeMap;

use super::super::{NestedPin, RedstoneVM};
use super::nested_definition::NestedDefinition;

/// Native verification projection of the recursive resident state. It is
/// compared against the JVM, never used to overwrite the native anchor.
pub(super) struct NestedProof {
    root: Vec<i32>,
    tree: Vec<i32>,
}

impl NestedProof {
    pub fn capture(vm: &RedstoneVM) -> Option<Self> {
        let count = i32::try_from(vm.active.len()).ok()?;
        let mut root = vec![
            1,
            1,
            i32::try_from(vm.size).ok()?,
            vm.tick as i32,
            (vm.tick >> 32) as i32,
            i32::from(vm.quiet),
            count,
        ];
        for &index in &vm.active {
            root.push(i32::try_from(index).ok()?);
        }
        root.push(count.checked_mul(8)?);
        for &index in &vm.active {
            root.extend(NestedDefinition::cell_state(vm.get(index))?);
        }
        let mut tree = Vec::new();
        Self::capture_tree(vm, &mut tree)?;
        Some(Self { root, tree })
    }

    pub fn matches(&self, frame: &[i32]) -> bool {
        let Some((length, tree)) = frame
            .get(self.root.len()..)
            .and_then(|tail| tail.split_first())
        else {
            return false;
        };
        frame.starts_with(&self.root) && *length == self.tree.len() as i32 && tree == self.tree
    }

    fn bus_level(vm: &RedstoneVM, index: u32, side: u8, channel: u16) -> u8 {
        vm.buses
            .as_ref()
            .and_then(|b| {
                let run = b
                    .alu_runs
                    .get(&index)?
                    .get(side as usize)
                    .copied()
                    .flatten()?;
                b.levels.get(run)?.get(channel as usize).copied()
            })
            .unwrap_or(0)
    }

    fn capture_tree(vm: &RedstoneVM, tree: &mut Vec<i32>) -> Option<()> {
        if vm.nested.is_empty() {
            return Some(());
        }
        let mut alus: Vec<_> = vm.nested.keys().copied().collect();
        alus.sort_unstable();
        tree.push(i32::try_from(alus.len()).ok()?);
        for &index in &alus {
            tree.extend([
                i32::try_from(index).ok()?,
                i32::from(vm.dirty.contains(&index)),
                i32::from(vm.unstable.contains(&index)),
            ]);
            let alu = vm.nested.get(&index)?;
            tree.push(i32::try_from(alu.wires.len()).ok()?);
            // The final route to one bus sink wins. Match each declared
            // contact exactly, including masked individual driver levels.
            let mut last_drive = BTreeMap::new();
            for (route, (_, sink)) in alu.wires.iter().enumerate() {
                if let NestedPin::Bus { side, channel } = sink {
                    last_drive.insert((*side, *channel), route);
                }
            }
            for (route, (source, sink)) in alu.wires.iter().enumerate() {
                let read = match source {
                    NestedPin::Bus { side, channel } => Self::bus_level(vm, index, *side, *channel),
                    _ => 0,
                };
                let (drive, level) = match sink {
                    NestedPin::Bus { side, channel }
                        if last_drive.get(&(*side, *channel)) == Some(&route) =>
                    {
                        (
                            alu.drives.get(&(*side, *channel)).copied().unwrap_or(0),
                            Self::bus_level(vm, index, *side, *channel),
                        )
                    }
                    _ => (0, 0),
                };
                tree.extend([i32::from(read), i32::from(drive), i32::from(level)]);
            }
        }
        let count = vm.nested.values().try_fold(0i32, |n, alu| {
            n.checked_add(i32::try_from(alu.chips.len()).ok()?)
        })?;
        tree.push(count);
        for index in alus {
            let alu = vm.nested.get(&index)?;
            for (child, &pending) in alu.chips.iter().zip(&alu.pending) {
                let child_vm = child.sim.resident_vm()?;
                let settled_on = child.settled_on.sample().unwrap_or_default();
                let state_words = i32::try_from(child_vm.active.len()).ok()?.checked_mul(8)?;
                tree.push(
                    6i32.checked_add(i32::try_from(settled_on.len()).ok()?)?
                        .checked_add(state_words)?,
                );
                tree.extend([
                    i32::try_from(child.left).ok()?,
                    i32::from(pending),
                    i32::from(child.settled_on.sample().is_some()),
                    i32::try_from(settled_on.len()).ok()?,
                ]);
                tree.extend(settled_on.iter().copied().map(i32::from));
                tree.extend([i32::from(child_vm.quiet), i32::from(child_vm.tick != 0)]);
                for &cell in &child_vm.active {
                    tree.extend(NestedDefinition::cell_state(child_vm.get(cell))?);
                }
                let length_index = tree.len();
                tree.push(0);
                Self::capture_tree(child_vm, tree)?;
                tree[length_index] = i32::try_from(tree.len() - length_index - 1).ok()?;
            }
        }
        Some(())
    }
}
