use genezis_contracts::PositiveInteger;
fn n(raw: &str) -> PositiveInteger {
    raw.parse().unwrap()
}

#[test]
fn exact_order_preserves_unbounded_configuration_revision_cas() {
    let ordered = [
        "1",
        "9",
        "10",
        "11",
        "99",
        "100",
        "101",
        "1000",
        "18446744073709551615",
        "18446744073709551616",
        "1e1000",
        "11e999",
        "2e1000",
    ];
    for (i, a) in ordered.iter().enumerate() {
        for (j, b) in ordered.iter().enumerate() {
            assert_eq!(n(a).cmp(&n(b)), i.cmp(&j));
        }
    }
}
#[test]
fn decimal_exponent_equivalence_is_consistent_with_eq() {
    for raw in ["100", "100.00", "1e2", "1000e-1", "0.1e3"] {
        assert_eq!(n(raw).cmp(&n("100")), std::cmp::Ordering::Equal);
        assert_eq!(n(raw), n("100"));
    }
}
#[test]
fn compact_enormous_exponents_and_virtual_suffixes_never_expand() {
    let exponent = "9".repeat(10_000);
    let a = n(&format!("1e{exponent}"));
    let b = n(&format!("2e{exponent}"));
    let c = n(&format!("10e{exponent}"));
    assert!(a < b && b < c);
    assert_eq!(a.to_string().len(), exponent.len() + 2);
    assert!(n("1234e10000") > n("1233e10000"));
    assert!(n("1234e10000") < n("12341e9999"));
}
#[test]
fn bounded_order_matches_native_values() {
    for a in 1..=128u64 {
        for b in 1..=128u64 {
            assert_eq!(n(&a.to_string()).cmp(&n(&b.to_string())), a.cmp(&b));
        }
    }
}
