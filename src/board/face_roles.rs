use super::{Node, Wire, server::side_index};
use yog_script_native::YsBoardFaceRoles;

/// One topology snapshot for both signal samples and the view. Parse
/// physical names only at the Rust host boundary; the generated model
/// applies the common wired/output rules without allocating.
pub(super) fn project(wires: &[Wire]) -> YsBoardFaceRoles {
    let mut roles = YsBoardFaceRoles::new();
    for wire in wires {
        if matches!(wire.from.node, Node::In | Node::Out)
            && let Some(face) = side_index(&wire.from.name)
        {
            roles.ys_MarkInput(i32::from(face));
        }
        if matches!(wire.to.node, Node::In | Node::Out)
            && let Some(face) = side_index(&wire.to.name)
        {
            if wire.to.node == Node::Out {
                roles.ys_MarkOutput(i32::from(face));
                if roles.ys_AllOutputs() {
                    break;
                }
            } else {
                roles.ys_MarkInput(i32::from(face));
            }
        }
    }
    roles
}
