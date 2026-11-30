use genezis_contracts::PositiveInteger;
use std::cmp::Ordering;
#[test]
fn versions_remain_exact_above_u64_and_with_compact_huge_exponents() {
    for (a, b, want) in [
        ("1", "1.0", Ordering::Equal),
        ("10e2", "1e3", Ordering::Equal),
        (
            "18446744073709551616",
            "18446744073709551615",
            Ordering::Greater,
        ),
        (
            "1e100000000000000000000000000000000000000",
            "9e99999999999999999999999999999999999999",
            Ordering::Greater,
        ),
        (
            "11e99999999999999999999999999999999999999",
            "1e100000000000000000000000000000000000000",
            Ordering::Greater,
        ),
        ("99", "100", Ordering::Less),
    ] {
        assert_eq!(
            a.parse::<PositiveInteger>()
                .unwrap()
                .cmp(&b.parse::<PositiveInteger>().unwrap()),
            want
        );
    }
}
