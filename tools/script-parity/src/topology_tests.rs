//! Sparse topology candidate: actual native graph parity is a separate JVM run.
use yog_script_analyze::{check, system};
use yog_script_run::{Interp, Program, Value};

const SCRIPT: &str = concat!(
    include_str!("../../../src/Simulation/WireTopology.ys"),
    "\ni32[] BuildTopology(i32 size, in i32[] cells, in i32[] kinds) => WireTopology.BuildTopology(size, in cells, in kinds);",
    "\ni32[] BuildNeighborhood(i32 size, in i32[] cells) => WireTopology.BuildNeighborhood(size, in cells);"
);

fn run(name: &str, size: i64, cells: &[i64], kinds: Option<&[i64]>) -> Vec<i64> {
    let checked = check("WireTopology.ys", SCRIPT);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let program = Program::of(&[&system::DECLS, &checked.file.decls]);
    let list = |values: &[i64]| Value::list(values.iter().copied().map(Value::Int).collect());
    let mut args = vec![Value::Int(size), list(cells)];
    if let Some(kinds) = kinds {
        args.push(list(kinds));
    }
    let Value::List(result) = Interp::new(&program)
        .call(name, args)
        .expect("build topology")
    else {
        panic!("expected packed graph")
    };
    result
        .borrow()
        .iter()
        .map(|value| match value {
            Value::Int(index) => *index,
            _ => panic!("expected integer index"),
        })
        .collect()
}

fn build(size: i64, cells: &[i64], kinds: &[i64]) -> Vec<i64> {
    run("BuildTopology", size, cells, Some(kinds))
}

#[test]
fn sparse_neighborhood_follows_slopes_across_air_without_index_wrap() {
    let mut expected = vec![-1; 42];
    expected[18 + 2] = 2; // lower wire 1 -> side air 2 -> upper wire 18
    expected[18 + 8 + 3] = 2; // lower wire 3 -> side air 2 -> upper wire 18
    expected[18 + 16 + 4 + 2] = 1; // upper wire 18 -> east air 19 -> lower wire 3
    expected[18 + 16 + 4 + 3] = 0; // upper wire 18 -> west air 17 -> lower wire 1
    assert_eq!(run("BuildNeighborhood", 4, &[1, 3, 18], None), expected);
    assert!(run("BuildNeighborhood", 4, &[3, 3], None).is_empty());
    assert!(run("BuildNeighborhood", 4, &[64], None).is_empty());
}

#[test]
fn no_wrap_at_edges_and_sparse_high_layers() {
    assert_eq!(build(4, &[3, 4], &[1, 1]), [2, 0, 3, 4, 0, 0, 0]);
    let base = 1_073_741_824 - 1024;
    assert_eq!(
        build(1024, &[base, base + 1], &[1, 1]),
        [2, 2, base, base + 1, 0, 1, 2, 1, 0]
    );
    assert_eq!(build(256, &[], &[]), [0, 0, 0]);
}

#[test]
fn climbs_and_descends_without_blocked_overhang() {
    // size=4; lower wire 1, solid step 2, upper wire 18, lower wire 3.
    assert_eq!(
        build(4, &[1, 2, 3, 18], &[1, 2, 1, 1]),
        [3, 4, 1, 3, 18, 0, 1, 2, 4, 2, 2, 1, 0]
    );
    // The solid at 17 cuts the climb from wire 1 only.
    assert_eq!(
        build(4, &[1, 2, 3, 17, 18], &[1, 2, 1, 2, 1]),
        [3, 2, 1, 3, 18, 0, 0, 1, 2, 2, 1]
    );
}

#[test]
fn malformed_sparse_grids_are_rejected() {
    for (size, cells, kinds) in [
        (0, &[][..], &[][..]),
        (3, &[][..], &[][..]),
        (1 << 30, &[][..], &[][..]),
        (4, &[0], &[]),
        (4, &[1, 1], &[1, 1]),
        (4, &[2, 1], &[1, 1]),
        (4, &[-1], &[1]),
        (4, &[64], &[1]),
        (4, &[1], &[0]),
    ] {
        assert!(build(size, cells, kinds).is_empty());
    }
}

#[test]
fn generated_java_accepted_by_backend() {
    let checked = check("WireTopology.ys", SCRIPT);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let generated = yog_script_java::compile("WireTopology.ys", SCRIPT, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    assert!(generated.source.contains("BuildTopology"));
    assert!(!generated.source.contains("dev.yog.script.Ref<"));
}
