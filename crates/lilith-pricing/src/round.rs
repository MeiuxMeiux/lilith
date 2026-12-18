//! The single rounding rule: basis points on cents, round half to even.

/// 10000 basis points = 100%.
pub const BPS_ONE: u32 = 10_000;

/// `cents * bps / 10000`, rounded half to even. Callers pass `cents >= 0` and
/// `bps <= 10000`, so the result is in `0..=cents` and never overflows.
pub fn bps_of(cents: i64, bps: u32) -> i64 {
    let n = i128::from(cents) * i128::from(bps);
    let d = i128::from(BPS_ONE);
    let q = n.div_euclid(d);
    let r = n.rem_euclid(d);
    let up = match (2 * r).cmp(&d) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Equal => q % 2 != 0,
        std::cmp::Ordering::Less => false,
    };
    let out = if up { q + 1 } else { q };
    // In range by the precondition; saturate rather than panic if misused.
    i64::try_from(out).unwrap_or(if out > 0 { i64::MAX } else { i64::MIN })
}

#[cfg(test)]
mod tests {
    use super::bps_of;

    #[test]
    fn half_to_even() {
        assert_eq!(bps_of(1, 5_000), 0); // 0.5 -> 0
        assert_eq!(bps_of(3, 5_000), 2); // 1.5 -> 2
        assert_eq!(bps_of(5, 5_000), 2); // 2.5 -> 2
        assert_eq!(bps_of(7, 5_000), 4); // 3.5 -> 4
        assert_eq!(bps_of(999, 1_000), 100); // 99.9 -> 100
        assert_eq!(bps_of(1_001, 1_000), 100); // 100.1 -> 100
        assert_eq!(bps_of(1_234, 10_000), 1_234);
        assert_eq!(bps_of(1_234, 0), 0);
    }
}
