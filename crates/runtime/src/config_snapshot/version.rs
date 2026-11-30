//! Exact ordering using PositiveInteger's compact canonical Display. No float,
//! u64 conversion or exponent expansion; cost is bounded by the input notation.
use genezis_contracts::PositiveInteger;
use std::cmp::Ordering;
fn add_length(exponent: &str, length: usize) -> String {
    let rhs = length.to_string();
    let mut a = exponent.bytes().rev();
    let mut b = rhs.bytes().rev();
    let mut carry = 0;
    let mut out = Vec::new();
    loop {
        let x = a.next();
        let y = b.next();
        if x.is_none() && y.is_none() && carry == 0 {
            break;
        }
        let sum = x.map_or(0, |v| v - b'0') + y.map_or(0, |v| v - b'0') + carry;
        out.push(b'0' + sum % 10);
        carry = sum / 10;
    }
    out.reverse();
    String::from_utf8(out).expect("decimal digits only")
}
pub(super) fn compare(a: &PositiveInteger, b: &PositiveInteger) -> Ordering {
    let a = a.to_string();
    let b = b.to_string();
    let (ad, ae) = a.split_once('e').expect("PositiveInteger compact notation");
    let (bd, be) = b.split_once('e').expect("PositiveInteger compact notation");
    let al = add_length(ae, ad.len());
    let bl = add_length(be, bd.len());
    let magnitude = al.len().cmp(&bl.len()).then_with(|| al.cmp(&bl));
    if magnitude != Ordering::Equal {
        return magnitude;
    }
    for i in 0..ad.len().max(bd.len()) {
        let a = ad.as_bytes().get(i).copied().unwrap_or(b'0');
        let b = bd.as_bytes().get(i).copied().unwrap_or(b'0');
        if a != b {
            return a.cmp(&b);
        }
    }
    Ordering::Equal
}
#[cfg(test)]
mod tests {
    use super::*;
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
            assert_eq!(compare(&a.parse().unwrap(), &b.parse().unwrap()), want);
        }
    }
}
