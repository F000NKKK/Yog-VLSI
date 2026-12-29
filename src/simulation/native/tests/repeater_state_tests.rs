use super::MAX_POWER;
use yog_script_native::YsRepeaterState;

// Previous native transition, retained only as an independent test oracle.
fn reference(mut power: u8, mut timer: u8, input: bool, delay: u8) -> (u8, u8) {
    let on = power > 0;
    if timer == 0 {
        if input == on {
            return (power, timer);
        }
        timer = delay;
    }
    timer -= 1;
    if timer == 0 {
        if on && !input {
            power = 0;
        } else if !on {
            power = MAX_POWER;
            if !input {
                timer = delay;
            }
        }
    }
    (power, timer)
}

#[test]
fn repeater_state_matches_every_normalized_delay_and_timer() {
    // All byte-valued delays and timers, and all legal redstone powers.
    let mut actual = YsRepeaterState::new(0, 0);
    for power in 0..=MAX_POWER {
        for timer in 0..=u8::MAX {
            actual.ys_Restore(i32::from(power), i32::from(timer));
            actual.ys_Lock();
            assert_eq!(
                (actual.ys_Power(), actual.ys_Timer()),
                (i32::from(power), 0)
            );
            for delay in 1..=u8::MAX {
                for input in [false, true] {
                    actual.ys_Restore(i32::from(power), i32::from(timer));
                    actual.ys_Advance(input, i32::from(delay), i32::from(MAX_POWER));
                    assert_eq!((actual.ys_Power(), actual.ys_Timer()), {
                        let (power, timer) = reference(power, timer, input, delay);
                        (i32::from(power), i32::from(timer))
                    });
                }
            }
        }
    }
}
