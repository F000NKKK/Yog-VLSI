use crate::board::{BoardView, Node, Wire};
use yog_script_native::YsGraphWireIndex;

/// The host retains typed wire endpoints; the authored index owns their
/// ordered per-slot membership for the three layout sweeps.
pub(super) struct Connections<'a> {
    wires: &'a [Wire],
    indexes: Option<(YsGraphWireIndex, YsGraphWireIndex)>,
}

impl<'a> Connections<'a> {
    pub(super) fn new(view: &'a BoardView) -> Self {
        // Scanning costs one comparison per chip/wire pair. A board with
        // fewer pairs than the dense slot domain does not amortize indexing.
        let pairs = view.chips.len().saturating_mul(view.wires.len());
        let indexes = (pairs > usize::from(u8::MAX) + 1).then(|| Self::index(&view.wires));
        Self {
            wires: &view.wires,
            indexes,
        }
    }

    fn index(wires: &[Wire]) -> (YsGraphWireIndex, YsGraphWireIndex) {
        let mut incoming = YsGraphWireIndex::new();
        let mut outgoing = YsGraphWireIndex::new();
        let mut slots: Vec<i32> = wires.iter().map(|w| Self::slot(w.to.node)).collect();
        incoming.ys_Rebuild(&slots);
        for (slot, wire) in slots.iter_mut().zip(wires) {
            *slot = Self::slot(wire.from.node);
        }
        outgoing.ys_Rebuild(&slots);
        (incoming, outgoing)
    }

    fn slot(node: Node) -> i32 {
        match node {
            Node::Chip(slot) => i32::from(slot),
            _ => -1,
        }
    }

    pub(super) fn incoming(&self, slot: u8) -> impl Iterator<Item = &Wire> {
        self.members(
            self.indexes.as_ref().map(|(input, _)| input),
            slot,
            |wire| wire.to.node,
        )
    }

    pub(super) fn outgoing(&self, slot: u8) -> impl Iterator<Item = &Wire> {
        self.members(
            self.indexes.as_ref().map(|(_, output)| output),
            slot,
            |wire| wire.from.node,
        )
    }

    fn members(
        &self,
        index: Option<&YsGraphWireIndex>,
        slot: u8,
        endpoint: impl Fn(&Wire) -> Node,
    ) -> impl Iterator<Item = &Wire> {
        let range = match index {
            Some(index) => {
                let slot = i32::from(slot);
                index.ys_Start(slot) as usize..index.ys_End(slot) as usize
            }
            None => 0..self.wires.len(),
        };
        range.filter_map(move |offset| match index {
            Some(index) => Some(&self.wires[index.ys_get_Item(offset as i32) as usize]),
            None => {
                let wire = &self.wires[offset];
                (endpoint(wire) == Node::Chip(slot)).then_some(wire)
            }
        })
    }
}
