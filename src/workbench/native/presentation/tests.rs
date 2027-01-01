use super::*;
use crate::content::Tier;
use crate::ui::workbench::BenchId;

fn state() -> BenchState {
    BenchState {
        session: 1,
        generation: 1,
        bench: BenchId {
            dimension: "fixture".into(),
            x: 0,
            y: 0,
            z: 0,
        },
        stored: [u64::MAX, 1, 0, 3, 5, 6],
        blueprint: BlueprintView::Design {
            name: "Fixture".into(),
            tier: Tier::ALL[0],
            ports: 0,
            blocks: 0,
            cost: [1, 2, 0, 3, 0, 0],
        },
        chip_free: true,
    }
}

fn reply(state: &BenchState) -> Presentation {
    let BlueprintView::Design { cost, .. } = state.blueprint else {
        panic!()
    };
    Presentation {
        valid: true,
        materials: Resource::ALL
            .iter()
            .enumerate()
            .map(|(i, r)| MaterialView {
                stored: r.shown(state.stored[i]),
                required: r.shown(cost[i]),
                vial: 0.0,
                cost_met: state.stored[i] >= cost[i],
            })
            .collect(),
        can_fabricate: false,
    }
}

#[test]
fn exact_unsigned_query_and_packet_schema_roundtrip() {
    let state = state();
    let q = PresentationQuery::from_state(&state);
    assert_eq!(q.stored[0], u64::MAX);
    assert_eq!(q.stored.len(), Resource::ALL.len());
    let bytes = yog_api::yog_data::to_bytes(&q);
    let decoded = yog_api::yog_data::read_bytes::<PresentationQuery>(&bytes).unwrap();
    assert_eq!(decoded.stored, q.stored);
    let bytes = yog_api::yog_data::to_bytes(&reply(&state));
    let decoded = yog_api::yog_data::read_bytes::<Presentation>(&bytes).unwrap();
    assert!(decoded.validated(&state).is_some());
}

#[test]
fn invalid_script_result_cannot_enable_fabrication_or_poison_vial() {
    let state = state();
    let mut invalid = reply(&state);
    invalid.can_fabricate = true;
    assert!(invalid.validated(&state).is_none());
    let mut invalid = reply(&state);
    invalid.materials[1].cost_met = true;
    assert!(invalid.validated(&state).is_none());
    let mut invalid = reply(&state);
    invalid.materials[0].vial = f32::NAN;
    assert!(invalid.validated(&state).is_none());
    let mut invalid = reply(&state);
    invalid.materials.pop();
    assert!(invalid.validated(&state).is_none());
}

#[test]
fn native_view_reads_bulk_snapshot_and_clears_it_on_next_state() {
    use crate::ui::workbench::WorkbenchVm;
    let state = state();
    let mut snapshot = reply(&state);
    // Distinct presentation-only values prove getters consume the cached
    // projection rather than re-running the native formatter per widget.
    snapshot.materials[0].stored = "projected".into();
    snapshot.materials[0].vial = 3.25;
    let mut vm = WorkbenchVm {
        state: Some(state.clone()),
        presentation: snapshot.validated(&state),
        ..Default::default()
    };
    assert_eq!(vm.generation.ys_Open(), state.generation);
    let resource = Resource::ALL[0];
    assert_eq!(vm.amount(resource), "projected");
    assert_eq!(vm.vial(resource), 3.25);
    assert!(!vm.can_fabricate());
    // With no script runtime in this native test, a refreshed state falls
    // back to the existing native behavior instead of retaining old data.
    vm.apply(state.clone());
    assert_eq!(vm.amount(resource), resource.shown(state.stored[0]));
    assert_eq!(vm.vial(resource), VIAL_HEIGHT);
}
