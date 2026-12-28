//! Shuffle timing. Steps go in pairs of 16ths (even, odd): the even step takes `swing` % of
//! the pair, the odd one the rest, so a pair always lasts two straight steps and the
//! quarters (steps 0, 4, 8, 12) never move. 50 % plays straight, 75 % is a dotted 3:1.

/// Length in samples of `step` (its parity is what counts), where `straight` is the length of a
/// straight 16th and `swing` the shuffle in percent, 50..=75. The odd step takes what the even
/// one leaves of the pair, so rounding never adds up across bars.
pub fn step_samples(step: usize, straight: u64, swing: u8) -> u64 {
    let even_samples = (2 * straight * u64::from(swing) + 50) / 100;
    return if step % 2 == 0 {
        even_samples
    } else {
        2 * straight - even_samples
    };
}

/// Where step `n` starts, in straight steps from the bar line, with `swing` as a fraction
/// (0.5..=0.75). Only odd steps move: step 1 at 66 % starts at 1.32. Negative `n` (a step of
/// the previous bar) is fine: `div_euclid` puts step -1 into the pair -2, -1.
pub fn step_start(n: i32, swing: f32) -> f32 {
    let pair = n.div_euclid(2) as f32;
    return if n % 2 == 0 {
        2.0 * pair
    } else {
        2.0 * pair + 2.0 * swing
    };
}

/// The step whose start is nearest to time `t` (in straight steps, as [`step_start`] gives
/// them), with `swing` as a fraction. Without shuffle it is `t.round()`. May be negative or
/// past the bar: the caller wraps it. `t` lies in pair `p = floor(t / 2)`, so only `2p`, the
/// swung `2p + 1` and the next pair's `2p + 2` can be nearest.
pub fn nearest_step(t: f32, swing: f32) -> i32 {
    let p = (t / 2.0).floor() as i32;

    [2 * p, 2 * p + 1, 2 * p + 2]
        .into_iter()
        .min_by(|&a, &b| {
            let da = (step_start(a, swing) - t).abs();
            let db = (step_start(b, swing) - t).abs();
            da.total_cmp(&db)
        })
        .unwrap()
}

#[cfg(test)]
mod tests {
    use crate::swing::{nearest_step, step_samples, step_start};

    #[test]
    fn straight_steps_are_all_alike() {
        assert_eq!(step_samples(0, 5512, 50), 5512);
        assert_eq!(step_samples(1, 5512, 50), 5512);
    }

    #[test]
    fn a_pair_keeps_its_length() {
        for swing in 50..=75 {
            assert_eq!(
                step_samples(0, 5513, swing) + step_samples(1, 5513, swing),
                2 * 5513
            );
        }
    }

    #[test]
    fn at_66_the_even_step_is_twice_the_odd_one() {
        let (even, odd) = (step_samples(0, 6000, 66), step_samples(1, 6000, 66));
        assert!((even as f32 / odd as f32 - 2.0).abs() < 0.07);
    }

    #[test]
    fn step_starts_move_only_the_odd_steps() {
        assert_eq!(step_start(4, 0.66), 4.0);
        assert!((step_start(5, 0.66) - 5.32).abs() < 1e-5);
        assert!((step_start(-1, 0.66) - (-0.68)).abs() < 1e-5);
    }

    #[test]
    fn nearest_step_of_a_late_odd_step() {
        // At 75 % step 1 starts at 1.5: a hit at 1.4 is on it, at 0.7 still on step 0.
        assert_eq!(nearest_step(1.4, 0.75), 1);
        assert_eq!(nearest_step(0.7, 0.75), 0);
        assert_eq!(nearest_step(1.8, 0.75), 2);
        assert_eq!(nearest_step(1.0, 0.5), 1);
    }
}
