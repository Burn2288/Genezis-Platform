use chrono::DateTime;

/// Calendar seconds plus an exact decimal fraction. No subnanosecond truncation.
/// Chrono's leap-second slot is retained separately from the preceding second.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct UtcTime {
    second: i64,
    leap: bool,
    fraction: String,
}
impl UtcTime {
    pub(super) fn parse(input: &str) -> Option<Self> {
        let body = input.strip_suffix('Z')?;
        let (whole, fraction) = body
            .split_once('.')
            .map_or((body, None), |(s, f)| (s, Some(f)));
        let b = whole.as_bytes();
        if b.len() != 19
            || b[4] != b'-'
            || b[7] != b'-'
            || !matches!(b[10], b'T' | b't')
            || b[13] != b':'
            || b[16] != b':'
            || b.iter()
                .enumerate()
                .any(|(i, c)| !matches!(i, 4 | 7 | 10 | 13 | 16) && !c.is_ascii_digit())
        {
            return None;
        }
        if fraction.is_some_and(|f| f.is_empty() || !f.bytes().all(|c| c.is_ascii_digit())) {
            return None;
        }
        let calendar =
            DateTime::parse_from_rfc3339(&format!("{}Z", whole.replace('t', "T"))).ok()?;
        Some(Self {
            second: calendar.timestamp(),
            leap: calendar.timestamp_subsec_nanos() >= 1_000_000_000,
            fraction: fraction.unwrap_or("").trim_end_matches('0').to_owned(),
        })
    }
    pub(super) fn plus_seconds(&self, seconds: i64) -> Option<Self> {
        Some(Self {
            second: self.second.checked_add(seconds)?,
            leap: self.leap,
            fraction: self.fraction.clone(),
        })
    }
}
