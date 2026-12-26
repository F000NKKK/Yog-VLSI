//! Containers and their items: hoppers, droppers, what comparators read.

use super::MAX_POWER;

use super::{BlockType, Cell, Facing, RedstoneVM, Slot, max_stack};

/// A container has one origin and at most one reciprocal chest half.
/// Keep membership by value so readers and inserts never allocate a list.
#[derive(Clone, Copy)]
struct ContainerMembers {
    cells: [u32; 2],
    count: usize,
}

impl ContainerMembers {
    fn new(primary: u32, partner: Option<u32>) -> Self {
        match partner {
            Some(partner) => Self {
                cells: [primary, partner],
                count: 2,
            },
            None => Self {
                cells: [primary, primary],
                count: 1,
            },
        }
    }

    fn iter(&self) -> impl Iterator<Item = u32> + '_ {
        self.cells[..self.count].iter().copied()
    }
}

impl RedstoneVM {
    /// The cells whose slots make up the container at `i` (a double chest
    /// is two).
    fn container(&self, i: u32) -> ContainerMembers {
        let partner = match self.get(i).block {
            BlockType::Container { partner: Some(d), .. } => self.at(i, d).filter(|&p| {
                matches!(self.get(p).block, BlockType::Container { partner: Some(back), .. } if back == d.opposite())
            }),
            _ => None,
        };
        ContainerMembers::new(i, partner)
    }

    /// How full the container at `i` is, as a comparator reads it.
    pub(super) fn fill(&self, i: u32) -> u8 {
        let (mut sum, mut slots, mut any) = (0.0f32, 0usize, false);
        for c in self.container(i).iter() {
            for &(id, n) in self.inventories.get(&c).into_iter().flatten() {
                slots += 1;
                if n > 0 {
                    any = true;
                    sum += n as f32 / max_stack(&self.items[id as usize]) as f32;
                }
            }
        }
        if !any || slots == 0 {
            0
        } else {
            (1.0 + sum / slots as f32 * f32::from(MAX_POWER - 1)).floor() as u8
        }
    }

    /// A comparator's back: a container's fill, through one solid block
    /// too; else the power coming in.
    pub(super) fn comparator_back(&self, i: u32, facing: Facing) -> u8 {
        let power = self.input_from(i, facing, true);
        let Some(b) = self.at(i, facing) else {
            return power;
        };
        let back = self.get(b);
        if back.holds_items() {
            return self.fill(b);
        }
        if back.is_solid()
            && power < MAX_POWER
            && let Some(b2) = self.at(b, facing)
            && self.get(b2).holds_items()
        {
            return power.max(self.fill(b2));
        }
        power
    }

    /// Takes one item out of the first non-empty slot of `from` (or a
    /// random one) that `to` takes; `to = None` throws it away.
    pub(super) fn transfer(&mut self, from: u32, to: Option<u32>, random: bool) -> bool {
        if random {
            self.transfer_random(from, to)
        } else {
            self.transfer_first(from, to)
        }
    }

    /// The first transferable slot in storage order. Failed inserts leave
    /// storage unchanged, so there is no need to snapshot every slot index.
    fn transfer_first(&mut self, from: u32, to: Option<u32>) -> bool {
        let mut next = 0;
        while let Some((slot, item)) = self.inventories.get(&from).and_then(|inv| {
            inv.iter()
                .enumerate()
                .skip(next)
                .find_map(|(slot, &(item, count))| (count > 0).then_some((slot, item)))
        }) {
            if self.transfer_slot(from, to, slot, item) {
                return true;
            }
            next = slot + 1;
        }
        false
    }

    /// Match the single-draw LCG rule in ItemTransferSystem.ys. Count and
    /// select by rank among nonempty slots; advance the seed even if that
    /// one destination rejects the chosen item.
    fn transfer_random(&mut self, from: u32, to: Option<u32>) -> bool {
        let Some(inv) = self.inventories.get(&from) else {
            return false;
        };
        let count = inv.iter().filter(|s| s.1 > 0).count();
        if count == 0 {
            return false;
        }
        let draw = yog_script_native::YsInventoryRandomState::new(self.rng as i64).ys_Advance();
        self.rng = draw.ys_Seed() as u64;
        let pick = draw.ys_Draw() as usize % count;
        let Some((slot, &(item, _))) = inv.iter().enumerate().filter(|(_, s)| s.1 > 0).nth(pick)
        else {
            return false;
        };
        self.transfer_slot(from, to, slot, item)
    }

    /// Publish the destination first, then decrement the same chosen source
    /// slot. This retains the existing behavior for overlapping chest halves.
    fn transfer_slot(&mut self, from: u32, to: Option<u32>, slot: usize, item: u16) -> bool {
        if to.is_some_and(|to| !self.insert(to, item)) {
            return false;
        }
        if let Some(s) = self
            .inventories
            .get_mut(&from)
            .and_then(|v| v.get_mut(slot))
        {
            s.1 -= 1;
        }
        true
    }

    /// Puts one `item` into the container at `to`.
    pub(super) fn insert(&mut self, to: u32, item: u16) -> bool {
        let max = max_stack(&self.items[item as usize]);
        let cells = self.container(to);
        for pass in 0..2 {
            for c in cells.iter() {
                let Some(inv) = self.inventories.get_mut(&c) else {
                    continue;
                };
                let found = inv.iter_mut().find(|s: &&mut Slot| {
                    if pass == 0 {
                        s.1 > 0 && s.0 == item && s.1 < max
                    } else {
                        s.1 == 0
                    }
                });
                if let Some(s) = found {
                    *s = (item, s.1 + 1);
                    return true;
                }
            }
        }
        false
    }

    /// Hoppers move an item every 4 steps unless powered; droppers drop
    /// theirs.
    pub(super) fn move_items(&mut self) {
        for k in 0..self.movers.len() {
            let Some(&i) = self.movers.get(k) else { break };
            let cell = *self.get(i);
            match cell.block {
                BlockType::Hopper { facing } => {
                    if cell.timer > 0 {
                        self.get_mut(i).timer -= 1;
                        if cell.timer > 1 {
                            continue;
                        }
                    }
                    if self.received(i, true) > 0 {
                        continue;
                    }
                    let out = self.at(i, facing).filter(|&t| self.get(t).holds_items());
                    let mut moved = out.is_some_and(|t| self.transfer(i, Some(t), false));
                    if let Some(up) = self
                        .at(i, Facing::Up)
                        .filter(|&u| self.get(u).holds_items())
                    {
                        moved |= self.transfer(up, Some(i), false);
                    }
                    if moved {
                        self.get_mut(i).timer = 4;
                    }
                }
                BlockType::Dropper { facing, .. } if cell.timer > 0 => {
                    self.get_mut(i).timer -= 1;
                    if cell.timer == 1 {
                        let to = self.at(i, facing).filter(|&t| self.get(t).holds_items());
                        self.transfer(i, to, true);
                    }
                }
                _ => {}
            }
        }
    }

    /// A repeater takes its input `delay` steps later; once on, it stays on
    /// at least `delay` steps. A powered repeater or comparator pointing
    /// into its side locks it as it is.
    pub(super) fn next_repeater(&self, i: u32, mut cell: Cell, delay: u8, facing: Facing) -> Cell {
        let locked = facing.sides().into_iter().any(|d| {
            let c = self.next(i, d);
            matches!(
                c.block,
                BlockType::Repeater { .. } | BlockType::Comparator { .. }
            ) && c.emits(d.opposite()).0 > 0
        });
        if locked {
            cell.timer = 0;
            return cell;
        }
        let input = self.input_from(i, facing, true) > 0;
        let on = cell.power > 0;
        if cell.timer == 0 {
            if input == on {
                return cell;
            }
            cell.timer = delay;
        }
        cell.timer -= 1;
        if cell.timer == 0 {
            if on && !input {
                cell.power = 0;
            } else if !on {
                cell.power = MAX_POWER;
                if !input {
                    // A short pulse still comes out `delay` steps long.
                    cell.timer = delay;
                }
            }
        }
        cell
    }
}
