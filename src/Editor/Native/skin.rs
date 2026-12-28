//! World adapter for the authored visible skin's ordered grid plan.

use yog_api::BlockPos;
use yog_api::yog_ids::{id, ns};
use yog_script_native::YsEditorGridFace;

use super::{DIMENSION_ID, positions};

#[cfg(test)]
#[path = "../Tests/skin_grid_tests.rs"]
mod tests;

const SKIN: &str = id!(ns::MINECRAFT, "light_gray_wool");
const GRID: &str = id!(ns::MINECRAFT, "cyan_wool");
const LIGHT: &str = id!(ns::MINECRAFT, "sea_lantern");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Material {
    Skin,
    Grid,
}

trait SkinTarget {
    fn fill(&mut self, from: BlockPos, to: BlockPos, material: Material);
    fn lantern(&mut self, at: BlockPos);
}

struct WorldSkin;

impl SkinTarget for WorldSkin {
    fn fill(&mut self, from: BlockPos, to: BlockPos, material: Material) {
        let block = match material {
            Material::Skin => SKIN,
            Material::Grid => GRID,
        };
        yog_api::event::world::fill_region(DIMENSION_ID, from, to, block);
    }

    fn lantern(&mut self, at: BlockPos) {
        yog_api::event::block::set_state(DIMENSION_ID, at, LIGHT);
    }
}

pub(super) fn paint_face(plan: YsEditorGridFace) {
    paint(&mut WorldSkin, plan);
}

/// Execute the grid plan in world order. The target receives no staged
/// vectors and the authored model never calls a game API.
fn paint(target: &mut impl SkinTarget, plan: YsEditorGridFace) {
    let (from, to) = positions(plan.ys_Face());
    target.fill(from, to, Material::Skin);
    let first = plan.ys_First().ys_Count();
    let second = plan.ys_Second().ys_Count();
    for index in 0..first {
        let (from, to) = positions(plan.ys_FirstLine(index));
        target.fill(from, to, Material::Grid);
    }
    for index in 0..second {
        let (from, to) = positions(plan.ys_SecondLine(index));
        target.fill(from, to, Material::Grid);
    }
    for a in 0..first {
        for b in 0..second {
            let (at, _) = positions(plan.ys_Crossing(a, b));
            target.lantern(at);
        }
    }
}
