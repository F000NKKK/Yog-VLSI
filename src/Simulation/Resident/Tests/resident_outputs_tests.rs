use std::collections::BTreeMap;
use yog_script_native::YsResidentOutputs;

/// Historical validation, kept in tests only as the independent oracle.
fn validate(previous: &BTreeMap<u32, u8>, budget: u32, reply: &[i32]) -> bool {
    let [steps, quiet, rows @ ..] = reply else {
        return false;
    };
    let (rows, rest) = rows.as_chunks::<2>();
    *steps >= 0
        && *steps <= budget as i32
        && (*quiet == 1 || (*quiet == 0 && *steps == budget as i32))
        && rest.is_empty()
        && rows.len() == previous.len()
        && rows
            .iter()
            .zip(previous.keys())
            .all(|(&[index, value], &expected)| {
                index == expected as i32 && (0..=15).contains(&value)
            })
}

fn initial(indices: &[u32]) -> BTreeMap<u32, u8> {
    indices
        .iter()
        .copied()
        .enumerate()
        .map(|(i, index)| (index, (i % 16) as u8))
        .collect()
}

fn projected(previous: &BTreeMap<u32, u8>) -> YsResidentOutputs {
    YsResidentOutputs::new(
        previous
            .iter()
            .flat_map(|(&id, &level)| [id as i32, i32::from(level)])
            .collect(),
        15,
    )
}

fn check(
    outputs: &mut YsResidentOutputs,
    previous: &mut BTreeMap<u32, u8>,
    budget: u32,
    reply: &[i32],
) {
    let valid = validate(previous, budget, reply);
    assert_eq!(
        outputs.ys_TryApply(budget, reply),
        valid,
        "budget={budget} reply={reply:?}"
    );
    if valid {
        for &[id, level] in reply[2..].as_chunks::<2>().0 {
            *previous.get_mut(&(id as u32)).unwrap() = level as u8;
        }
    }
    for (&id, &level) in previous.iter() {
        assert_eq!(outputs.ys_Get(id), level, "index={id}");
    }
    for id in [
        0,
        1,
        2,
        0x7fff_fffe,
        0x7fff_ffff,
        0x8000_0000,
        0x8000_0001,
        0xffff_ffff,
    ] {
        assert_eq!(outputs.ys_Get(id), previous.get(&id).copied().unwrap_or(0));
    }
}

#[test]
fn resident_projection_matches_original_unsigned_btree_order_transactionally() {
    let indices = [0, 7, 0x7fff_ffff, 0x8000_0000, 0x8000_0010, 0xffff_ffff];
    let mut previous = initial(&indices);
    let mut outputs = projected(&previous);
    // Initial values, including the unsigned discontinuity, are observable.
    for (&id, &value) in &previous {
        assert_eq!(outputs.ys_Get(id), value);
    }
    let mut random = 0x594f475343617374u64;
    for frame in 0..8192u32 {
        random = random
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let budget = match frame % 16 {
            0 => u32::MAX,
            1 => 0x8000_0000,
            2 => i32::MAX as u32,
            _ => (random as u32) % 33,
        };
        let mut reply = vec![budget as i32, (frame % 2) as i32];
        for (i, id) in indices.iter().enumerate() {
            reply.extend([*id as i32, ((random >> (i * 4)) & 15) as i32]);
        }
        // Corrupt every field shape, including the last row after a valid prefix.
        match frame % 11 {
            0 => {}
            1 => {
                reply.pop();
            }
            2 => reply.push(0),
            3 => reply[0] = -1,
            4 => reply[1] = 2,
            5 => reply[2] ^= 1,
            6 => {
                let n = reply.len();
                reply[n - 1] = 16;
            }
            7 => {
                let n = reply.len();
                reply[n - 1] = -1;
            }
            8 => {
                reply[4] = reply[2];
            }
            9 => {
                reply.swap(2, 4);
            }
            _ => {
                reply[0] = 0;
                reply[1] = 1;
            }
        }
        check(&mut outputs, &mut previous, budget, &reply);
    }
}

#[test]
fn empty_and_single_port_frames_preserve_signed_budget_contract() {
    for indices in [&[][..], &[u32::MAX][..]] {
        let mut previous = initial(indices);
        let mut outputs = projected(&previous);
        for budget in [0, 1, 32, i32::MAX as u32, 0x8000_0000, u32::MAX] {
            for steps in [-1, 0, 1, 31, 32, i32::MAX] {
                for quiet in [-1, 0, 1, 2] {
                    let mut reply = vec![steps, quiet];
                    for &id in indices {
                        reply.extend([id as i32, 15]);
                    }
                    check(&mut outputs, &mut previous, budget, &reply);
                    check(&mut outputs, &mut previous, budget, &reply[..1]);
                }
            }
        }
    }
}
