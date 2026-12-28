//! Bulk presentation adapter for the script-authored workbench view model.
use super::{BenchState, BlueprintView, Resource, VIAL_FULL_LOG10, VIAL_HEIGHT};
use yog_api::Schema;

#[derive(Schema)]
struct PresentationQuery {
    stored: Vec<i64>,
    cost: Vec<i64>,
    units: Vec<i64>,
    has_design: bool,
    chip_free: bool,
    vial_height: f32,
    full_log10: f32,
}

#[derive(Debug, Schema)]
pub(super) struct MaterialView {
    pub(super) stored: String,
    pub(super) required: String,
    pub(super) vial: f32,
    pub(super) cost_met: bool,
}

#[derive(Debug, Schema)]
pub(super) struct Presentation {
    valid: bool,
    materials: Vec<MaterialView>,
    pub(super) can_fabricate: bool,
}

impl PresentationQuery {
    fn from_state(state: &BenchState) -> Option<Self> {
        let cost = match &state.blueprint {
            BlueprintView::Design { cost, .. } => *cost,
            _ => Default::default(),
        };
        let units = Resource::ALL
            .iter()
            .map(|r| i64::try_from(r.unit().max(1)))
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        Some(Self {
            stored: state.stored.iter().map(|&n| n as i64).collect(),
            cost: cost.iter().map(|&n| n as i64).collect(),
            units,
            has_design: matches!(state.blueprint, BlueprintView::Design { .. }),
            chip_free: state.chip_free,
            vial_height: VIAL_HEIGHT,
            full_log10: VIAL_FULL_LOG10,
        })
    }
}

impl Presentation {
    pub(super) fn project(state: &BenchState) -> Option<Self> {
        if std::env::var_os("YOG_VLSI_SCRIPT_WORKBENCH").as_deref()
            != Some(std::ffi::OsStr::new("1"))
        {
            return None;
        }
        let query = PresentationQuery::from_state(state)?;
        let reply: Self = yog_api::call_export("yog-vlsi", "workbench_presentation", &query)?;
        reply.validated(state)
    }

    fn validated(self, state: &BenchState) -> Option<Self> {
        let cost = match &state.blueprint {
            BlueprintView::Design { cost, .. } => *cost,
            _ => Default::default(),
        };
        let can_fabricate = matches!(state.blueprint, BlueprintView::Design { .. })
            && state.chip_free
            && state
                .stored
                .iter()
                .zip(cost)
                .all(|(&have, need)| have >= need);
        if !self.valid
            || self.materials.len() != Resource::ALL.len()
            || self.can_fabricate != can_fabricate
            || self.materials.iter().enumerate().any(|(i, row)| {
                !row.vial.is_finite()
                    || !(0.0..=VIAL_HEIGHT).contains(&row.vial)
                    || row.cost_met != (state.stored[i] >= cost[i])
                    || row.stored.is_empty()
                    || row.required.is_empty()
            })
        {
            return None;
        }
        Some(self)
    }

    pub(super) fn material(&self, resource: Resource) -> &MaterialView {
        &self.materials[resource.index()]
    }
}

#[cfg(test)]
mod tests;
