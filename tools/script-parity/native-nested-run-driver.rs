include!("nested-run-generated.rs");

fn source(seed: &mut u64, count: usize) -> Vec<u32> {
    let mut ids = Vec::new();
    for _ in 0..count {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        ids.push(match *seed >> 61 {
            0 => 0,
            1 => i32::MAX as u32,
            2 => i32::MAX as u32 + 1,
            3 => u32::MAX,
            _ => (*seed >> 32) as u32,
        });
    }
    ids.sort_unstable();
    ids
}

fn main() {
    let schedule = YsNestedRunSchedule::new();
    let mut seed = 0x7d74ef9a95c32;
    let mut total = 0;
    let mut digest = 0xcbf29ce484222325u64;
    for n in 0..8192 {
        let sources = [
            source(&mut seed, n % 17),
            source(&mut seed, n % 19),
            source(&mut seed, n % 23),
        ];
        let mut expected = sources.concat();
        expected.sort_unstable();
        expected.dedup();
        let [mut a, mut b, mut c] = sources.each_ref().map(|s| s.iter().copied());
        let mut reads = [0; 3];
        let [ra, rb, rc] = &mut reads;
        let mut result = Vec::with_capacity(expected.len());
        let pointer = result.as_ptr();
        schedule.ys_Merge(
            || {
                *ra += 1;
                a.next().map_or(-1, i64::from)
            },
            || {
                *rb += 1;
                b.next().map_or(-1, i64::from)
            },
            || {
                *rc += 1;
                c.next().map_or(-1, i64::from)
            },
            |id| result.push(u32::try_from(id).unwrap()),
        );
        assert_eq!(result, expected);
        assert_eq!(result.as_ptr(), pointer);
        assert_eq!(reads, sources.each_ref().map(|s| s.len() + 1));
        total += result.len();
        for id in result {
            digest = (digest ^ u64::from(id)).wrapping_mul(1099511628211);
        }
    }
    println!(
        "PASS: 8192 sorted unions, {total} unique IDs, exact source consumption, digest {digest:x}"
    );
}
