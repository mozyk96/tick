//! Unsigned invariant division by rounded-up reciprocal.

pub(super) fn magic(divisor: u64, width: u8) -> Option<(u64, u8)> {
    if divisor <= 1 || divisor.is_power_of_two() || divisor.ilog2() >= u32::from(width) {
        return None;
    }
    let d = u128::from(divisor);
    let shift = divisor.ilog2();
    let scale = 1u128 << (u32::from(width) + shift);
    let multiplier = scale.div_ceil(d);
    // For x < 2^width, x * (multiplier*d - scale) < scale when
    // the reciprocal error is at most 2^shift. Therefore the added
    // fractional part is < 1/d and cannot carry across a quotient boundary.
    if multiplier * d - scale <= (1 << shift) {
        Some((multiplier as u64, shift as u8))
    } else {
        None
    }
}

#[test]
fn reciprocals_are_exact_exhaustively_at_small_width() {
    for d in 2..256 {
        if let Some((m, s)) = magic(d, 8) {
            for x in 0..256 {
                assert_eq!((x * m) >> (8 + s), x / d, "{x}/{d}");
            }
        }
    }
    for width in [32, 64] {
        let max = u64::MAX >> (64 - width);
        for d in [3, 5, 7, 10, 11, 100, max / 2, max] {
            if let Some((m, s)) = magic(d, width) {
                for x in [0, 1, d - 1, d, d + u64::from(d < max), max - 1, max] {
                    assert_eq!(
                        (u128::from(x) * u128::from(m)) >> (width + s),
                        u128::from(x / d)
                    );
                }
            }
        }
    }
    assert_eq!(magic(10, 64), Some((0xcccc_cccc_cccc_cccd, 3)));
}
