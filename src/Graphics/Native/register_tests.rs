use super::reg;

#[test]
fn register_addresses_keep_the_hardware_protocol() {
    assert_eq!(
        [
            reg::CMD,
            reg::COLOR,
            reg::BG,
            reg::X,
            reg::Y,
            reg::X2,
            reg::Y2,
            reg::VPTR,
            reg::VDATA,
            reg::IPTR,
            reg::IDATA,
            reg::MODE,
            reg::FIRST,
            reg::COUNT,
            reg::YAW,
            reg::PITCH,
            reg::ROLL,
            reg::SCALE,
            reg::SPIN_YAW,
            reg::SPIN_PITCH,
            reg::SPIN_ROLL,
            reg::WIDTH,
            reg::HEIGHT,
        ],
        std::array::from_fn::<_, 23, _>(|index| index as u8),
    );
    assert_eq!(reg::COUNT_OF, 23);
    assert_eq!(reg::HIGH, 255);
}

#[test]
fn all_register_words_match_the_original_bus_protocol() {
    for address in 0..=u8::MAX {
        for low in 0..=u8::MAX {
            let signed = matches!(address, 8 | 18 | 19 | 20);
            let expected = if signed {
                low as i8 as i16 as u16
            } else {
                u16::from(low)
            };
            assert_eq!(reg::decode(address, low, None), expected);
            for high in 0..=u8::MAX {
                assert_eq!(
                    reg::decode(address, low, Some(high)),
                    (u16::from(high) << 8) | u16::from(low),
                );
            }
        }
    }
}

#[test]
fn gpu_consumes_the_latched_byte_once_even_for_unknown_registers() {
    let mut gpu = super::Gpu::default();
    gpu.write_register(reg::HIGH, 0x12);
    gpu.write_register(reg::HIGH, 0x34);
    gpu.write_register(reg::X, 0x56);
    assert_eq!(gpu.regs[reg::X as usize], 0x3456);
    gpu.write_register(reg::Y, 0x80);
    assert_eq!(gpu.regs[reg::Y as usize], 0x80);

    gpu.write_register(reg::HIGH, 0xAB);
    gpu.write_register(254, 0xCD);
    gpu.write_register(reg::SPIN_YAW, 0x80);
    assert_eq!(gpu.regs[reg::SPIN_YAW as usize], 0xFF80);
}
