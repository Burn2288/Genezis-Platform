use std::str::FromStr;

use genezis_contracts::{PositiveInteger, PositiveIntegerError};

fn number(token: &str) -> PositiveInteger {
    PositiveInteger::from_str(token).unwrap()
}

#[test]
fn equality_is_exact_beyond_u64_and_float_precision() {
    assert_ne!(
        number("18446744073709551615"),
        number("18446744073709551616")
    );
    assert_eq!(
        number("18446744073709551616"),
        number("184467440737095516160e-1")
    );
    assert_ne!(number("9007199254740992"), number("9007199254740993"));
    assert_eq!(number("123000"), number("1.23000e5"));
    assert_eq!(number("1"), number("0.01e2"));
    assert_eq!(number("100"), number("100.000e-0"));
}

#[test]
fn scaled_one_400_and_scaled_one_fraction_400_are_exact() {
    let scaled = format!("1{}e-400", "0".repeat(400));
    let fraction = format!("0.{}1e400", "0".repeat(399));
    assert_eq!(number(&scaled), number("1"));
    assert_eq!(number(&fraction), number("1"));
    assert!(format!("{scaled}1").parse::<PositiveInteger>().is_err());
}

#[test]
fn enormous_exponents_are_exact_and_remain_compact() {
    let exponent = "9".repeat(400);
    let same_exponent_plus_one = format!("1{}", "0".repeat(400));
    let value = number(&format!("10e{exponent}"));
    assert_eq!(value, number(&format!("1e{same_exponent_plus_one}")));
    assert_eq!(value.to_string(), format!("1e{same_exponent_plus_one}"));
    assert!(value.to_string().len() < 500);
    assert_ne!(value, number(&format!("2e{same_exponent_plus_one}")));
    assert!(format!("1e-{exponent}").parse::<PositiveInteger>().is_err());
}

#[test]
fn rejects_invalid_json_number_tokens_in_full() {
    for token in [
        "", " ", " 1", "1 ", "+1", "01", "00.1e1", ".1", "1.", "1e", "1e+", "1e--1", "1e1.0",
        "1_0", "1x", "1 2", "NaN", "Infinity", "null", "true", "\"1\"", "[]", "{}", "١", "1\n",
        "-01", "0x10",
    ] {
        assert_eq!(
            token.parse::<PositiveInteger>(),
            Err(PositiveIntegerError::InvalidSyntax),
            "{token:?}"
        );
    }
}

#[test]
fn rejects_zero_negative_and_nonintegral_numbers_without_rounding() {
    for token in [
        "0",
        "0.000e999",
        "-0",
        "-1",
        "-1e999",
        "0.5",
        "1.01",
        "1e-1",
        "1001e-3",
        "9007199254740992.1",
        "1.0000000000000000000000000000000001",
    ] {
        assert_eq!(
            token.parse::<PositiveInteger>(),
            Err(PositiveIntegerError::NotPositiveInteger),
            "{token:?}"
        );
    }
}

#[test]
fn canonical_display_round_trips_and_debug_redacts_the_value() {
    for token in ["1", "1000", "100.1e2", "0.00010e5", "12e+000000003"] {
        let value = number(token);
        assert_eq!(number(&value.to_string()), value);
        assert_eq!(format!("{value:?}"), "PositiveInteger([redacted])");
        assert_eq!(value.clone(), value);
    }
}

#[test]
fn exponent_near_the_config_file_budget_has_no_machine_integer_ceiling() {
    let exponent = "9".repeat(60_000);
    let next_exponent = format!("1{}", "0".repeat(60_000));
    let value = number(&format!("10e{exponent}"));
    assert_eq!(value, number(&format!("1e{next_exponent}")));
    assert_eq!(value.to_string().len(), 60_003);
}
