use genezis_contracts::PositiveInteger;

fn number(token: &str) -> PositiveInteger {
    token.parse().unwrap()
}

#[test]
fn minimum_zero_one_and_u64_boundary_are_exact() {
    let one = number("1");
    assert!(one.is_at_least_u64(0));
    assert!(one.is_at_least_u64(1));
    assert!(!one.is_at_least_u64(2));
    assert!(!one.is_at_least_u64(u64::MAX));
    assert!(!number("18446744073709551614").is_at_least_u64(u64::MAX));
    assert!(number("18446744073709551615").is_at_least_u64(u64::MAX));
    assert!(number("18446744073709551616").is_at_least_u64(u64::MAX));
    assert!(number("184467440737095516160e-1").is_at_least_u64(u64::MAX));
}

#[test]
fn equal_digit_counts_compare_virtual_trailing_zeros() {
    for (token, minimum, expected) in [
        ("1e2", 99, true),
        ("1e2", 100, true),
        ("1e2", 101, false),
        ("12e2", 1199, true),
        ("12e2", 1200, true),
        ("12e2", 1201, false),
        ("0.00123e6", 1230, true),
        ("0.00123e6", 1231, false),
        ("9e18", 9_000_000_000_000_000_001, false),
    ] {
        assert_eq!(number(token).is_at_least_u64(minimum), expected);
    }
}

#[test]
fn equivalent_decimal_and_exponent_forms_give_identical_comparisons() {
    let forms = ["123000", "1.23e5", "1230000e-1", "0.000123e9"];
    for minimum in [0, 123_000, 123_001, u64::MAX] {
        for token in forms {
            assert_eq!(number(token).is_at_least_u64(minimum), 123_000 >= minimum);
        }
    }
}

#[test]
fn huge_exponent_and_long_significand_do_not_need_expansion() {
    let exponent = "9".repeat(60_000);
    let huge = number(&format!("1e{exponent}"));
    for minimum in [0, 1, u64::MAX] {
        assert!(huge.is_at_least_u64(minimum));
    }
    assert!(number(&"9".repeat(60_000)).is_at_least_u64(u64::MAX));
}

#[test]
fn bounded_comparisons_match_native_ordering_across_decimal_lengths() {
    let values = [
        1,
        9,
        10,
        11,
        99,
        100,
        101,
        999,
        1000,
        1200,
        u64::MAX - 1,
        u64::MAX,
    ];
    let minima = [
        0,
        1,
        9,
        10,
        11,
        99,
        100,
        101,
        999,
        1000,
        1200,
        u64::MAX - 1,
        u64::MAX,
    ];
    for value in values {
        let integer = number(&value.to_string());
        for minimum in minima {
            assert_eq!(integer.is_at_least_u64(minimum), value >= minimum);
        }
    }
}
