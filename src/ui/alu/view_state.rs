//! Compact ALU screen bindings. The graph owns the full board snapshot.

use crate::board::{AluId, BoardView};
use crate::content::Tier;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct AluViewState {
    pub(super) alu: AluId,
    pub(super) tier: Tier,
    pub(super) working: usize,
    pub(super) has_wires: bool,
}

impl From<&BoardView> for AluViewState {
    fn from(board: &BoardView) -> Self {
        Self {
            alu: board.alu.clone(),
            tier: board.tier,
            working: board.chips.iter().filter(|chip| chip.active).count(),
            has_wires: !board.wires.is_empty(),
        }
    }
}
