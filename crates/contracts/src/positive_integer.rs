use std::{error::Error, fmt, str::FromStr};

use num_bigint::{BigInt, BigUint};

/// An exact JSON number whose mathematical value is an integer greater than zero.
///
/// Canonical storage is significant decimal digits without leading or trailing
/// zeros, multiplied by ten to an arbitrary-size nonnegative exponent. Parsing
/// never converts through floating point or expands the exponent into zeros.
#[derive(Clone, PartialEq, Eq)]
pub struct PositiveInteger {
    digits: String,
    exponent: BigUint,
}

impl PositiveInteger {
    /// Compares the exact value with a bounded minimum without expanding zeros.
    ///
    /// The minimum has at most 20 decimal digits. Compare its digit count with
    /// the significant digits and exponent first, then inspect at most those
    /// 20 digits, treating the power of ten as virtual trailing zeros.
    pub fn is_at_least_u64(&self, minimum: u64) -> bool {
        use std::cmp::Ordering;

        if minimum == 0 {
            return true;
        }
        let minimum = minimum.to_string();
        if self.digits.len() > minimum.len() {
            return true;
        }
        let padding = minimum.len() - self.digits.len();
        match self.exponent.cmp(&BigUint::from(padding)) {
            Ordering::Greater => return true,
            Ordering::Less => return false,
            Ordering::Equal => {}
        }
        for (index, expected) in minimum.bytes().enumerate() {
            let actual = self.digits.as_bytes().get(index).copied().unwrap_or(b'0');
            match actual.cmp(&expected) {
                Ordering::Greater => return true,
                Ordering::Less => return false,
                Ordering::Equal => {}
            }
        }
        true
    }
}

impl Ord for PositiveInteger {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let length = &self.exponent + BigUint::from(self.digits.len());
        let other_length = &other.exponent + BigUint::from(other.digits.len());
        length.cmp(&other_length).then_with(|| {
            // Equal total lengths: compare significant digits with virtual zero
            // suffixes. Work is bounded by the stored input, never the exponent.
            (0..self.digits.len().max(other.digits.len()))
                .map(|i| {
                    self.digits
                        .as_bytes()
                        .get(i)
                        .copied()
                        .unwrap_or(b'0')
                        .cmp(&other.digits.as_bytes().get(i).copied().unwrap_or(b'0'))
                })
                .find(|ordering| !ordering.is_eq())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    }
}
impl PartialOrd for PositiveInteger {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositiveIntegerError {
    InvalidSyntax,
    NotPositiveInteger,
}

impl fmt::Display for PositiveIntegerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidSyntax => "expected a complete JSON number token",
            Self::NotPositiveInteger => "expected a positive mathematical integer",
        })
    }
}

impl Error for PositiveIntegerError {}

impl FromStr for PositiveInteger {
    type Err = PositiveIntegerError;

    fn from_str(token: &str) -> Result<Self, Self::Err> {
        use PositiveIntegerError::{InvalidSyntax, NotPositiveInteger};

        let bytes = token.as_bytes();
        let mut cursor = 0;
        let negative = bytes.first() == Some(&b'-');
        if negative {
            cursor += 1;
        }
        let integer_start = cursor;
        match bytes.get(cursor) {
            Some(b'0') => cursor += 1,
            Some(b'1'..=b'9') => {
                cursor += 1;
                while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                    cursor += 1;
                }
            }
            _ => return Err(InvalidSyntax),
        }
        let integer_end = cursor;
        let mut fraction_start = cursor;
        let mut fraction_end = cursor;
        if bytes.get(cursor) == Some(&b'.') {
            cursor += 1;
            fraction_start = cursor;
            while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                cursor += 1;
            }
            fraction_end = cursor;
            if fraction_start == fraction_end {
                return Err(InvalidSyntax);
            }
        }
        let mut exponent = BigInt::from(0u8);
        if matches!(bytes.get(cursor), Some(b'e' | b'E')) {
            cursor += 1;
            let exponent_negative = bytes.get(cursor) == Some(&b'-');
            if matches!(bytes.get(cursor), Some(b'+' | b'-')) {
                cursor += 1;
            }
            let start = cursor;
            while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                cursor += 1;
            }
            if start == cursor {
                return Err(InvalidSyntax);
            }
            exponent = BigInt::parse_bytes(&bytes[start..cursor], 10).ok_or(InvalidSyntax)?;
            if exponent_negative {
                exponent = -exponent;
            }
        }
        if cursor != bytes.len() {
            return Err(InvalidSyntax);
        }
        if negative {
            return Err(NotPositiveInteger);
        }

        let mut coefficient = String::from(&token[integer_start..integer_end]);
        coefficient.push_str(&token[fraction_start..fraction_end]);
        let coefficient = coefficient.trim_start_matches('0');
        if coefficient.is_empty() {
            return Err(NotPositiveInteger);
        }
        let significant = coefficient.trim_end_matches('0');
        let trailing_zeros = coefficient.len() - significant.len();
        exponent += BigInt::from(trailing_zeros);
        exponent -= BigInt::from(fraction_end - fraction_start);
        let exponent = exponent.to_biguint().ok_or(NotPositiveInteger)?;
        Ok(Self {
            digits: significant.to_owned(),
            exponent,
        })
    }
}

/// Compact exact numeric notation; it never expands a large power of ten.
impl fmt::Display for PositiveInteger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}e{}", self.digits, self.exponent)
    }
}

/// Debug deliberately omits numeric content, including in derived config Debug.
impl fmt::Debug for PositiveInteger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PositiveInteger([redacted])")
    }
}
