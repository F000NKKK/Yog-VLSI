use super::{drain, BlockPos, Call, CALLS};

const CAPABILITY: &str = "yog-vlsi:digital";
const CAPACITY: u16 = 256;
const WIDTH: u16 = 18;

fn base(stored: u16) -> u8 {
    (stored.clamp(1, CAPACITY - WIDTH + 1) - 1) as u8
}

/// Actual Pipes response frames include arbitrary byte levels, not just 15.
/// Each authored pattern encodes the previous hardware protocol's 18 channels.
pub(super) fn pattern(dimension: &str, channel: u8) -> u8 {
    let parts: Vec<_> = dimension
        .split(':')
        .skip(1)
        .map(|p| p.parse::<u8>().unwrap())
        .collect();
    let [base, data, register, toggle] = parts.as_slice() else {
        panic!("invalid display fixture");
    };
    let relative = channel.checked_sub(*base).unwrap();
    let bit = match relative {
        0..=7 => (data >> relative) & 1,
        8..=15 => (register >> (relative - 8)) & 1,
        16 => *toggle,
        _ => panic!("read of ACK or a channel outside the display"),
    };
    if bit == 0 {
        0
    } else {
        128 + relative
    }
}

/// The superseded Rust controller, including its little-endian reads, lazy
/// toggle transition, callback ordering and provider error handling.
fn previous(dimension: &str, position: BlockPos, stored: u16, old: bool) -> Option<String> {
    let pos = || yog_pipes::PipePos {
        dim: dimension.into(),
        x: position.x,
        y: position.y,
        z: position.z,
    };
    let bit = |offset: u8| {
        yog_pipes::level(CAPABILITY.into(), pos(), base(stored) + offset)
            .and_then(Result::ok)
            .unwrap_or(0)
            > 0
    };
    let toggle = bit(16);
    if toggle != old {
        let byte = |from: u8| (0..8).fold(0u8, |b, i| b | (u8::from(bit(from + i)) << i));
        let (data, register) = (byte(0), byte(8));
        CALLS
            .lock()
            .unwrap()
            .push(Call::DisplayRegister(register, data, toggle));
    }
    yog_pipes::emit(
        CAPABILITY.into(),
        pos(),
        base(stored) + 17,
        if toggle { 15 } else { 0 },
    )
    .unwrap_or_else(|| Err("Yog Pipes isn't loaded".into()))
    .err()
}

fn compare(
    service: &yog_script_native::YsDisplayBusService,
    dimension: &str,
    position: BlockPos,
    stored: u16,
    old: bool,
) {
    let expected_error = previous(dimension, position, stored, old);
    let expected = drain();
    let actual_error = service.ys_Tick(
        dimension,
        position,
        i32::from(stored),
        old,
        |register, data, toggle| {
            CALLS
                .lock()
                .unwrap()
                .push(Call::DisplayRegister(register, data, toggle));
        },
    );
    assert_eq!(actual_error, expected_error, "{dimension}:{stored}:{old}");
    assert_eq!(
        drain(),
        expected,
        "display frames {dimension}:{stored}:{old}"
    );
}

pub(super) fn cases(position: BlockPos) {
    let service = yog_script_native::YsDisplayBusService::new(CAPABILITY, i32::from(CAPACITY));
    assert_eq!(
        yog_script_native::YsDisplayBusService::k_Width,
        i32::from(WIDTH)
    );
    let mut count = 0;
    for stored in [0, 1, 2, 128, 239, 240, u16::MAX] {
        assert_eq!(
            service.ys_FirstChannel(i32::from(stored)),
            i32::from(base(stored)) + 1
        );
        for (data, register) in [(0, 0), (255, 255), (165, 90), (1, 128), (128, 1), (85, 170)] {
            for toggle in [0, 1] {
                for old in [false, true] {
                    let dimension = format!("display:{}:{data}:{register}:{toggle}", base(stored));
                    compare(&service, &dimension, position, stored, old);
                    count += 1;
                }
            }
        }
        for dimension in [
            "test:live",
            "test:high",
            "test:zero",
            "test:error",
            "test:failed",
            "test:missing",
            "test:bad",
            "玩家🌍",
        ] {
            for old in [false, true] {
                compare(&service, dimension, position, stored, old);
                count += 1;
            }
        }
    }
    assert_eq!(count, 280);
    println!(
        "PASS {count} display bus service cases: exact SDK frames, little-endian bytes, lazy register write and ACK order"
    );
}
