use yog_script_native::{YsGraphPoint, YsGraphPositionIndex};

/// Positions accumulated over the layout sweeps. The first distinct slot
/// fits inline; the second promotes to the authored dense protocol table.
/// Empty and fully manually placed boards allocate nothing here.
pub(super) enum FlowPositions {
    Empty,
    Single(u8, (f32, f32)),
    Dense(YsGraphPositionIndex),
    #[cfg(test)]
    Sparse(std::collections::HashMap<u8, (f32, f32)>),
}

impl FlowPositions {
    pub(super) fn position(&self, slot: u8) -> Option<(f32, f32)> {
        match self {
            Self::Empty => None,
            Self::Single(key, point) => (*key == slot).then_some(*point),
            Self::Dense(at) => {
                let slot = i32::from(slot);
                at.ys_Contains(slot).then(|| {
                    let p = at.ys_Position(slot);
                    (p.ys_X(), p.ys_Y())
                })
            }
            #[cfg(test)]
            Self::Sparse(at) => at.get(&slot).copied(),
        }
    }

    pub(super) fn set_position(&mut self, slot: u8, position: (f32, f32)) {
        let p = YsGraphPoint::new(position.0, position.1);
        match self {
            Self::Empty => *self = Self::Single(slot, position),
            Self::Single(key, point) if *key == slot => *point = position,
            Self::Single(key, point) => {
                let mut at = YsGraphPositionIndex::new();
                at.ys_Set(i32::from(*key), YsGraphPoint::new(point.0, point.1));
                at.ys_Set(i32::from(slot), p);
                *self = Self::Dense(at);
            }
            Self::Dense(at) => at.ys_Set(i32::from(slot), p),
            #[cfg(test)]
            Self::Sparse(at) => {
                at.insert(slot, position);
            }
        }
    }
}
