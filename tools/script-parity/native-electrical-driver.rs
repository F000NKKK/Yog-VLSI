use electrical::{
    YsBoardGeometry as Geometry, YsCellElectrical as Electrical, YsPowerBeforeWire as Before,
    YsPowerReception as Reception, YsWireScratch as Scratch, YsWireTopology as Topology,
};
use std::io::{Cursor, Read};

struct Fixture(Cursor<Vec<u8>>);
impl Fixture {
    fn open(path: &str, magic: i32) -> Self {
        let mut this = Self(Cursor::new(std::fs::read(path).unwrap()));
        assert_eq!(this.integer(), magic);
        assert_eq!(this.integer(), 1);
        this
    }
    fn integer(&mut self) -> i32 {
        let mut bytes = [0; 4];
        self.0.read_exact(&mut bytes).unwrap();
        i32::from_le_bytes(bytes)
    }
    fn array(&mut self, count: usize) -> Vec<i32> {
        (0..count).map(|_| self.integer()).collect()
    }
    fn more(&self) -> bool {
        self.0.position() < self.0.get_ref().len() as u64
    }
}
fn compare(electrical: &Electrical, expected: &[i32]) {
    assert_eq!(expected.len(), electrical.ys_Count() as usize * 4);
    for (rank, item) in expected.chunks_exact(4).enumerate() {
        let rank = rank as i32;
        let (mut mask, mut weak, mut strong) = (0, 0, 0);
        for face in 0..6 {
            if electrical.ys_Connects(rank, face) {
                mask |= 1 << face;
            }
            weak |= electrical.ys_WeakAt(rank, face) << (face * 4);
            strong |= electrical.ys_StrongAt(rank, face) << (face * 4);
        }
        assert_eq!(
            [electrical.ys_Kind(rank), mask, weak, strong],
            item,
            "rank {rank}"
        );
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mut data = Fixture::open(&args[1], 0x454c4556);
    let mut electrical = Electrical::new(1);
    let mut single = 0;
    while data.more() {
        let (code, power, port, watched) = (
            data.integer(),
            data.integer(),
            data.integer(),
            data.integer(),
        );
        assert!(electrical.ys_Calculate(&[code], &[power], &[port], &[watched]));
        compare(&electrical, &data.array(4));
        single += 1;
    }
    let mut data = Fixture::open(&args[2], 0x53485056);
    let mut geometry = Geometry::new();
    let mut previous = Vec::new();
    let mut last_size = -1;
    let mut before = Before::new(0);
    let mut after = Reception::new(0);
    let (mut cases, mut cells, mut ranks, mut wire_levels) = (0, 0usize, 0usize, 0usize);
    let mut topology = Topology::new();
    while data.more() {
        let count = usize::try_from(data.integer()).unwrap();
        let size = data.integer();
        let indices = data.array(count);
        let (mut codes, mut powers, mut ports, mut watched) = (
            Vec::with_capacity(count),
            Vec::with_capacity(count),
            Vec::with_capacity(count),
            Vec::with_capacity(count),
        );
        for _ in 0..count {
            codes.push(data.integer());
            powers.push(data.integer());
            ports.push(data.integer());
            watched.push(data.integer());
        }
        let expected_electrical = data.array(count * 4);
        let near = data.array(count * 6);
        let slopes = data.array(count * 8);
        let expected_before = data.array(count * 3);
        let expected_power = data.array(count);
        let expected_after = data.array(count * 2);
        if last_size != size || previous != indices {
            assert!(geometry.ys_Replace(size, &indices));
            previous = indices.clone();
            last_size = size;
            electrical = Electrical::new(count as i32);
            before = Before::new(count as i32);
            after = Reception::new(count as i32);
        }
        assert!(electrical.ys_Calculate(&codes, &powers, &ports, &watched));
        compare(&electrical, &expected_electrical);
        for i in 0..count {
            let r = i as i32;
            assert_eq!(geometry.ys_Index(r), indices[i]);
            assert_eq!(geometry.ys_Rank(indices[i]), r);
            for f in 0..6 {
                assert_eq!(geometry.ys_Neighbor(r, f), near[i * 6 + f as usize]);
            }
            for f in 0..4 {
                assert_eq!(geometry.ys_Above(r, f), slopes[i * 8 + f as usize]);
                assert_eq!(geometry.ys_Below(r, f), slopes[i * 8 + 4 + f as usize]);
            }
        }
        assert!(before.ys_Calculate(&electrical, &geometry));
        assert!(topology.ys_Build(&geometry, &electrical));
        let wires = topology.ys_Count();
        let mut scratch = Scratch::new(wires);
        let sources: Vec<_> = (0..wires)
            .map(|w| before.ys_WireSource(topology.ys_CellRank(w)))
            .collect();
        scratch.ys_Propagate(&sources, &topology);
        let mut settled = powers.clone();
        let snapshot = scratch.ys_Snapshot();
        for w in 0..wires {
            let rank = topology.ys_CellRank(w) as usize;
            assert_eq!(snapshot[w as usize], expected_power[rank]);
            settled[rank] = snapshot[w as usize];
        }
        wire_levels += wires as usize;
        assert!(after.ys_Calculate(&electrical, &geometry, &before, &settled));
        for i in 0..count {
            let r = i as i32;
            assert_eq!(
                [
                    before.ys_WirePoints(r),
                    before.ys_SolidStrong(r),
                    before.ys_WireSource(r)
                ],
                expected_before[i * 3..i * 3 + 3],
                "before {cases}:{i}"
            );
            assert_eq!(
                [after.ys_SolidWeak(r), after.ys_Received(r)],
                expected_after[i * 2..i * 2 + 2],
                "after {cases}:{i}"
            );
        }
        cases += 1;
        cells += count;
        ranks += count * 14;
    }
    let mut data = Fixture::open(&args[3], 0x4c505456);
    let mut native_wires = Fixture::open(&args[4], 0x52495756);
    let (mut graphs, mut edges, mut graph_wires, mut independent_levels) =
        (0, 0usize, 0usize, 0usize);
    while data.more() {
        let size = data.integer();
        let count = data.integer() as usize;
        let words = data.integer() as usize;
        let indices = data.array(count);
        let kinds = data.array(count);
        let expected = data.array(words);
        let codes: Vec<_> = kinds
            .iter()
            .map(|kind| if *kind == 1 { 3 } else { 1 })
            .collect();
        let mut electrical = Electrical::new(count as i32);
        let zeros = vec![0; count];
        assert!(electrical.ys_Calculate(&codes, &zeros, &zeros, &zeros));
        assert!(geometry.ys_Replace(size, &indices));
        assert!(topology.ys_Build(&geometry, &electrical));
        let wires = topology.ys_Count() as usize;
        let edge_count = topology.ys_EdgeCount() as usize;
        assert_eq!([wires as i32, edge_count as i32], expected[..2]);
        for w in 0..wires {
            assert_eq!(
                indices[topology.ys_CellRank(w as i32) as usize],
                expected[2 + w]
            );
        }
        for w in 0..=wires {
            assert_eq!(topology.ys_Offset(w as i32), expected[2 + wires + w]);
        }
        for e in 0..edge_count {
            assert_eq!(topology.ys_Target(e as i32), expected[3 + 2 * wires + e]);
        }
        if native_wires.more() {
            assert_eq!(native_wires.integer(), wires as i32);
            assert_eq!(native_wires.integer(), edge_count as i32);
            let sources = native_wires.array(wires);
            assert_eq!(
                native_wires.array(wires + 1),
                expected[2 + wires..3 + 2 * wires]
            );
            assert_eq!(native_wires.array(edge_count), expected[3 + 2 * wires..]);
            let levels = native_wires.array(wires);
            let mut scratch = Scratch::new(wires as i32);
            scratch.ys_Propagate(&sources, &topology);
            assert_eq!(scratch.ys_Snapshot(), levels);
            independent_levels += wires;
        }
        graphs += 1;
        edges += edge_count;
        graph_wires += wires;
    }
    assert!(!native_wires.more());
    println!(
        "PASS {graphs} CSR graphs, {edges} edges, {graph_wires} wires, {independent_levels} independent attenuation levels"
    );
    println!(
        "PASS {single} single-cell cases, {cases} snapshots, {cells} board cells, {ranks} geometry ranks; {wire_levels} generated wire levels; no oracle inputs to post-wire"
    );
}
