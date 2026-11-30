//! Short provisioning window, exact fractional comparisons; no clock override.
use super::{InstalledVerifierError as E, Result};
use chrono::{DateTime, SecondsFormat};
use serde::Deserialize;
use std::{
    cmp::Ordering,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
#[derive(Clone, Eq, PartialEq)]
struct Stamp {
    second: i64,
    leap: bool,
    fraction: String,
}
impl Ord for Stamp {
    fn cmp(&self, other: &Self) -> Ordering {
        self.second
            .cmp(&other.second)
            .then(self.leap.cmp(&other.leap))
            .then_with(|| {
                let n = self.fraction.len().max(other.fraction.len());
                for i in 0..n {
                    let a = self.fraction.as_bytes().get(i).copied().unwrap_or(b'0');
                    let b = other.fraction.as_bytes().get(i).copied().unwrap_or(b'0');
                    if a != b {
                        return a.cmp(&b);
                    }
                }
                Ordering::Equal
            })
    }
}
impl PartialOrd for Stamp {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
fn parse(s: &str, allow_validated_leap: bool) -> Result<Stamp> {
    let body = s.strip_suffix('Z').ok_or(E::Time)?;
    let (whole, fraction) = body.split_once('.').map_or((body, ""), |(s, f)| (s, f));
    let b = whole.as_bytes();
    if b.len() != 19
        || b[4] != b'-'
        || b[7] != b'-'
        || !matches!(b[10], b'T' | b't')
        || b[13] != b':'
        || b[16] != b':'
        || b.iter()
            .enumerate()
            .any(|(i, b)| !matches!(i, 4 | 7 | 10 | 13 | 16) && !b.is_ascii_digit())
        || body.contains('.') && fraction.is_empty()
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(E::Time);
    }
    let date = DateTime::parse_from_rfc3339(&format!("{}Z", whole.replace('t', "T")))
        .map_err(|_| E::Time)?;
    let leap = date.timestamp_subsec_nanos() >= 1_000_000_000;
    if leap && !allow_validated_leap {
        return Err(E::Time);
    }
    Ok(Stamp {
        second: date.timestamp(),
        leap,
        fraction: fraction.trim_end_matches('0').into(),
    })
}
fn system(now: SystemTime) -> Result<(Stamp, String)> {
    let duration = now.duration_since(UNIX_EPOCH).map_err(|_| E::Time)?;
    let seconds = i64::try_from(duration.as_secs()).map_err(|_| E::Time)?;
    let date = DateTime::from_timestamp(seconds, duration.subsec_nanos()).ok_or(E::Time)?;
    let text = date.to_rfc3339_opts(SecondsFormat::Nanos, true);
    Ok((parse(&text, false)?, text))
}
pub(super) struct Window {
    start: Stamp,
    end: Stamp,
}
impl Window {
    pub(super) fn parse(start: &str, end: &str) -> Result<Self> {
        let start = parse(start, false)?;
        let end = parse(end, false)?;
        let maximum = Stamp {
            second: start.second.checked_add(300).ok_or(E::Time)?,
            leap: false,
            fraction: start.fraction.clone(),
        };
        if start >= end || end > maximum {
            return Err(E::Time);
        }
        Ok(Self { start, end })
    }
    pub(super) fn check(&self, now: SystemTime) -> Result<String> {
        let (point, text) = system(now)?;
        if point < self.start || point >= self.end {
            return Err(E::Time);
        }
        Ok(text)
    }
}
pub(super) fn elapsed(start: SystemTime, end: SystemTime, monotonic: Duration) -> Result<()> {
    let wall = end.duration_since(start).map_err(|_| E::Time)?;
    let difference = if wall > monotonic {
        wall - monotonic
    } else {
        monotonic - wall
    };
    if difference > Duration::from_secs(2) {
        return Err(E::Time);
    }
    Ok(())
}
// Called only after the accepted verifier has validated full shape, duplicates,
// signature, leap calendar and lifetime. Recheck freshness at final return time.
pub(super) fn authorization_current(bytes: &[u8], now: SystemTime) -> Result<()> {
    #[derive(Deserialize)]
    struct T {
        issued_at: String,
        expires_at: String,
    }
    let value: T = serde_json::from_slice(bytes).map_err(|_| E::Time)?;
    let current = system(now)?.0;
    if current < parse(&value.issued_at, true)? || current >= parse(&value.expires_at, true)? {
        return Err(E::Time);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn at(s: u64, n: u32) -> SystemTime {
        UNIX_EPOCH + Duration::new(s, n)
    }
    #[test]
    fn window_is_positive_at_most_300s_and_expiry_is_exclusive() {
        let w = Window::parse("1970-01-01T00:01:40Z", "1970-01-01T00:06:40Z").unwrap();
        assert!(w.check(at(100, 0)).is_ok());
        assert!(w.check(at(399, 999999999)).is_ok());
        assert!(w.check(at(400, 0)).is_err());
        for (a, b) in [
            ("1970-01-01T00:00:00Z", "1970-01-01T00:00:00Z"),
            ("1970-01-01T00:00:01Z", "1970-01-01T00:00:00Z"),
            ("1970-01-01T00:00:00Z", "1970-01-01T00:05:00.0000000001Z"),
            ("1990-12-31T23:59:60Z", "1991-01-01T00:00:01Z"),
        ] {
            assert!(Window::parse(a, b).is_err());
        }
    }
    #[test]
    fn subnanoseconds_not_truncated_and_padding_is_equivalent() {
        let w = Window::parse(
            "1970-01-01T00:01:40.0000000001Z",
            "1970-01-01T00:01:41.0000000001Z",
        )
        .unwrap();
        assert!(w.check(at(100, 0)).is_err());
        assert!(w.check(at(100, 1)).is_ok());
        assert!(w.check(at(101, 0)).is_ok());
        assert!(
            parse("1970-01-01T00:00:00.1Z", false).unwrap()
                == parse("1970-01-01T00:00:00.1000Z", false).unwrap()
        );
    }
    #[test]
    fn stale_future_backward_and_clock_jump_fail() {
        let w = Window::parse("1970-01-01T00:01:40Z", "1970-01-01T00:02:00Z").unwrap();
        assert!(w.check(at(99, 999999999)).is_err());
        assert!(w.check(at(121, 0)).is_err());
        assert!(elapsed(at(101, 0), at(100, 0), Duration::ZERO).is_err());
        assert!(elapsed(at(100, 0), at(110, 0), Duration::from_secs(1)).is_err());
        assert!(elapsed(at(100, 0), at(101, 0), Duration::from_secs(1)).is_ok());
    }
    #[test]
    fn accepted_authorization_is_rechecked_after_io() {
        let auth=br#"{"issued_at":"1970-01-01T00:01:40Z","expires_at":"1970-01-01T00:01:41.0000000001Z"}"#;
        assert!(authorization_current(auth, at(101, 0)).is_ok());
        assert!(authorization_current(auth, at(101, 1)).is_err());
    }
}

#[cfg(test)]
mod escaped_tests {
    use super::*;
    use crate::release_authorization::{
        ExpectedRelease, TrustedIssuerRegistry, TrustedTime, verify,
    };
    #[test]
    fn strings_escaped_in_valid_signed_authorization_preserve_final_time_check() {
        let cases: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../docs/development/DEV-03/fixtures/cases.json"
        ))
        .unwrap();
        let v = &cases[0]["variants"][0];
        let e = &v["expected"];
        let f = &v["facts"];
        let expected = ExpectedRelease {
            deployment_id: e["deployment_id"].as_str().unwrap(),
            channel: e["channel"].as_str().unwrap(),
            release_id: e["release_id"].as_str().unwrap(),
            source_commit: e["source_commit"].as_str().unwrap(),
            source_tree: e["source_tree"].as_str().unwrap(),
            release_manifest_sha256: f["release_manifest_sha256"].as_str().unwrap(),
            migration_plan_sha256: f["migration_plan_sha256"].as_str().unwrap(),
            phase0_checksum: f["phase0_checksum"].as_str().unwrap(),
            migration_from: 0,
            migration_target: 2,
        };
        let original = include_str!(
            "../../../../docs/development/DEV-03/fixtures/blobs/fe6edb26acb1d2614103eff0af61139d3264997ebe52fed9b55db22b4538676b.bytes"
        );
        let parsed: serde_json::Value = serde_json::from_str(original).unwrap();
        let mut escaped = original.to_owned();
        for field in ["issued_at", "expires_at"] {
            let raw = parsed[field].as_str().unwrap();
            escaped = escaped.replace(
                &serde_json::to_string(raw).unwrap(),
                &format!("\"{}\"", raw.replace('T', r"\u0054")),
            );
        }
        let registry = TrustedIssuerRegistry::from_trusted_json(include_bytes!(
            "../../../../docs/development/DEV-03/fixtures/registry.json"
        ))
        .unwrap();
        let now = "2026-11-30T12:00:00Z";
        assert!(
            verify(
                original.as_bytes(),
                Some(&registry),
                Some(&expected),
                TrustedTime::KnownUtc(now)
            )
            .is_ok()
        );
        assert!(
            verify(
                escaped.as_bytes(),
                Some(&registry),
                Some(&expected),
                TrustedTime::KnownUtc(now)
            )
            .is_ok()
        );
        let system = UNIX_EPOCH
            + Duration::from_secs(DateTime::parse_from_rfc3339(now).unwrap().timestamp() as u64);
        assert!(authorization_current(original.as_bytes(), system).is_ok());
        assert!(authorization_current(escaped.as_bytes(), system).is_ok());
    }
}
