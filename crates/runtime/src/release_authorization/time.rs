use chrono::DateTime;

// Finite history of positive UTC leap seconds, through 2016-12-31.
// POSIX thresholds of the following midnight; unknown :60 labels fail closed.
// https://www.nist.gov/pml/time-and-frequency-division/time-realization/leap-seconds
// https://www.rfc-editor.org/rfc/rfc3339#section-5.7
const LEAP_TRANSITIONS: &[i64] = &[
    78796800,   // 1972-07-01
    94694400,   // 1973-01-01
    126230400,  // 1974-01-01
    157766400,  // 1975-01-01
    189302400,  // 1976-01-01
    220924800,  // 1977-01-01
    252460800,  // 1978-01-01
    283996800,  // 1979-01-01
    315532800,  // 1980-01-01
    362793600,  // 1981-07-01
    394329600,  // 1982-07-01
    425865600,  // 1983-07-01
    489024000,  // 1985-07-01
    567993600,  // 1988-01-01
    631152000,  // 1990-01-01
    662688000,  // 1991-01-01
    709948800,  // 1992-07-01
    741484800,  // 1993-07-01
    773020800,  // 1994-07-01
    820454400,  // 1996-01-01
    867715200,  // 1997-07-01
    915148800,  // 1999-01-01
    1136073600, // 2006-01-01
    1230768000, // 2009-01-01
    1341100800, // 2012-07-01
    1435708800, // 2015-07-01
    1483228800, // 2017-01-01
];

/// Elapsed seconds including known inserted UTC seconds, plus an exact fraction.
/// No subnanosecond truncation and no runtime clock or network acquisition.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct UtcTime {
    second: i64,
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
        let posix = calendar.timestamp();
        let is_leap = calendar.timestamp_subsec_nanos() >= 1_000_000_000;
        if is_leap
            && LEAP_TRANSITIONS
                .binary_search(&posix.checked_add(1)?)
                .is_err()
        {
            return None;
        }
        let inserted = LEAP_TRANSITIONS.partition_point(|&threshold| threshold <= posix) as i64;
        Some(Self {
            second: posix
                .checked_add(inserted)?
                .checked_add(i64::from(is_leap))?,
            fraction: fraction.unwrap_or("").trim_end_matches('0').to_owned(),
        })
    }
    pub(super) fn plus_seconds(&self, seconds: i64) -> Option<Self> {
        Some(Self {
            second: self.second.checked_add(seconds)?,
            fraction: self.fraction.clone(),
        })
    }
}
