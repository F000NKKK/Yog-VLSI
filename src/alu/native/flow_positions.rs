use yog_api::graphics::Vec2;
use yog_script_native::YsGraphPositionIndex;

/// Native Canvas coordinates are still tuples. The authored index owns all
/// presence, storage and promotion policy; the old stores are test oracles.
pub(super) enum FlowPositions {
    Authored(YsGraphPositionIndex),
    #[cfg(test)]
    Dense(Vec<bool>, Vec<Vec2>),
    #[cfg(test)]
    Sparse(std::collections::HashMap<u8, (f32, f32)>),
}

impl FlowPositions {
    pub(super) fn new() -> Self {
        Self::Authored(YsGraphPositionIndex::new())
    }

    #[cfg(test)]
    pub(super) fn dense_reference() -> Self {
        Self::Dense(vec![false; 256], vec![Vec2::default(); 256])
    }

    pub(super) fn position(&self, slot: u8) -> Option<(f32, f32)> {
        match self {
            Self::Authored(at) => at.ys_Position(i32::from(slot)).map(|p| (p.x, p.y)),
            #[cfg(test)]
            Self::Dense(present, at) => present[usize::from(slot)].then(|| {
                let p = at[usize::from(slot)];
                (p.x, p.y)
            }),
            #[cfg(test)]
            Self::Sparse(at) => at.get(&slot).copied(),
        }
    }

    pub(super) fn set_position(&mut self, slot: u8, position: (f32, f32)) {
        let p = Vec2::new(position.0, position.1);
        match self {
            Self::Authored(at) => at.ys_Set(i32::from(slot), p),
            #[cfg(test)]
            Self::Dense(present, at) => {
                at[usize::from(slot)] = p;
                present[usize::from(slot)] = true;
            }
            #[cfg(test)]
            Self::Sparse(at) => {
                at.insert(slot, position);
            }
        }
    }
}
