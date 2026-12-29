//! Mathematical graph checks for the candidate attenuation kernel. Full
//! topology, component timing and native VM parity are separate stages.

use yog_script_analyze::{check, system};
use yog_script_run::{Interp, Program, Value};

const SCRIPT: &str = concat!(
    include_str!("../fixtures/WirePropagation.ys"),
    "\n",
    include_str!("../../../src/simulation/wires/models/WireTopology.ys"),
    "\n",
    include_str!("../../../src/simulation/cells/models/BoardGeometry.ys"),
    "\n",
    include_str!("../../../src/simulation/components/systems/CellElectrical.ys"),
    "\n",
    include_str!("../../../src/simulation/cells/models/BlockCode.ys"),
    "\n",
    include_str!("../../../src/simulation/cells/models/FaceDirection.ys"),
    "\n",
    include_str!("../../../src/simulation/wires/systems/WireScratch.ys"),
    "\n",
    include_str!("../../../src/simulation/wires/systems/WireWorkspace.ys"),
    "\ni32[] SettleWire(in i32[] sources, in i32[] offsets, in i32[] links) => WirePropagation.SettleWire(in sources, in offsets, in links);"
);

fn settle(sources: &[i64], offsets: &[i64], links: &[i64]) -> Vec<i64> {
    let checked = check("WirePropagation.ys", SCRIPT);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let program = Program::of(&[&system::DECLS, &checked.file.decls]);
    let args = [sources, offsets, links]
        .into_iter()
        .map(|values| Value::list(values.iter().copied().map(Value::Int).collect()))
        .collect();
    let Value::List(levels) = Interp::new(&program)
        .call("SettleWire", args)
        .expect("settle")
    else {
        panic!("expected a level array")
    };
    levels
        .borrow()
        .iter()
        .map(|value| match value {
            Value::Int(level) => *level,
            _ => panic!("expected integer power"),
        })
        .collect()
}

// Independent, simultaneous relaxation: each path of length k can convey
// at most source - k. The signal reach cannot exceed 14 edges.
fn reference(sources: &[i64], edges: &[Vec<usize>]) -> Vec<i64> {
    let mut power = sources.to_vec();
    for _ in 0..14 {
        let mut next = power.clone();
        for (from, targets) in edges.iter().enumerate() {
            for &to in targets {
                next[to] = next[to].max(power[from] - 1);
            }
        }
        if next == power {
            break;
        }
        power = next;
    }
    power
}

fn compare(sources: &[i64], edges: &[Vec<usize>]) {
    let mut offsets = vec![0];
    let mut links = Vec::new();
    for targets in edges {
        links.extend(
            targets
                .iter()
                .map(|&index| i64::try_from(index).expect("wire index")),
        );
        offsets.push(i64::try_from(links.len()).expect("edge count"));
    }
    assert_eq!(settle(sources, &offsets, &links), reference(sources, edges));
}

#[test]
fn competing_sources_and_signal_reach() {
    let mut edges = vec![vec![]; 40];
    for index in 0..39 {
        edges[index].push(index + 1);
        edges[index + 1].push(index);
    }
    let mut sources = vec![0; edges.len()];
    sources[0] = 15;
    sources[31] = 11;
    compare(&sources, &edges);
    sources.fill(0);
    compare(&sources, &edges);
    compare(&[], &[]);
}

#[test]
fn cycles_duplicate_edges_and_isolated_components() {
    compare(
        &[15, 2, 0, 0, 5, 0, 0],
        &[
            vec![1, 1, 2],
            vec![2],
            vec![0, 2, 3],
            vec![],
            vec![5],
            vec![4],
            vec![],
        ],
    );
}

#[test]
fn randomized_directed_graphs_match_simultaneous_relaxation() {
    let mut state = 0x4bf1_8a29_u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        usize::try_from(state).expect("32-bit seed")
    };
    for _ in 0..128 {
        let count = next() % 80 + 1;
        let sources = (0..count)
            .map(|_| i64::try_from(next() % 16).expect("power"))
            .collect::<Vec<_>>();
        let edges = (0..count)
            .map(|_| (0..next() % 5).map(|_| next() % count).collect())
            .collect::<Vec<Vec<usize>>>();
        compare(&sources, &edges);
    }
}

#[test]
fn malformed_graphs_are_rejected() {
    for (sources, offsets, links) in [
        (&[15][..], &[0][..], &[][..]),
        (&[16], &[0, 0], &[]),
        (&[-1], &[0, 0], &[]),
        (&[0, 0], &[0, 1, 0], &[]),
        (&[15], &[0, 1], &[1]),
        (&[15], &[0, 1], &[-1]),
    ] {
        assert!(settle(sources, offsets, links).is_empty());
    }
}

#[test]
fn generated_java_accepted_by_backend() {
    let checked = check("WirePropagation.ys", SCRIPT);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let generated = yog_script_java::compile("WirePropagation.ys", SCRIPT, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    assert!(generated.source.contains("SettleWire"));
    assert!(generated.source.contains("WireWorkspace"));
    assert!(!generated.source.contains("dev.yog.script.Ref<"));
    assert!(!generated.source.contains("YogServices"));
}
