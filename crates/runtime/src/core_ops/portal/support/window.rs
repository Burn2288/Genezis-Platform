//! Fixed-offset project schedules. Monday is bit zero. Unix day zero was Thursday.
pub(super) fn minute(s: &str) -> Option<i64> {
    let (h, m) = s.split_once(':')?;
    if h.len() != 2 || m.len() != 2 || !h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let h = h.parse::<i64>().ok()?;
    let m = m.parse::<i64>().ok()?;
    (h < 24 && m < 60).then_some(h * 60 + m)
}
pub(super) fn offset(zone: &str) -> Option<i64> {
    let n = if let Some(t) = zone.strip_prefix("UTC-") {
        -minute(t)?
    } else {
        minute(zone.strip_prefix("UTC+")?)?
    };
    ((-720..=840).contains(&n) && n % 15 == 0).then_some(n)
}

// Some(None) means open. Some(Some(t)) means closed until t UTC.
pub(super) fn window(
    now: i64,
    days: u8,
    start: &str,
    end: &str,
    zone: &str,
) -> Option<Option<i64>> {
    let (start, end) = (minute(start)? * 60, minute(end)? * 60);
    if start >= end || !(1..128).contains(&days) {
        return None;
    }
    let local = now.checked_add(offset(zone)? * 60)?;
    let weekday = (local.div_euclid(86400) + 3).rem_euclid(7);
    let time = local.rem_euclid(86400);
    for d in 0..=7 {
        if days & (1 << ((weekday + d) % 7)) == 0 {
            continue;
        }
        if d == 0 && time >= end {
            continue;
        }
        if d == 0 && time >= start {
            return Some(None);
        }
        return Some(Some(now.checked_add(d * 86400 + start - time)?));
    }
    None
}
#[test]
fn boundaries() {
    let mon = 4 * 86400;
    let at = |t| window(mon + t, 31, "07:00", "15:00", "UTC+00:00");
    assert_eq!(at(25199), Some(Some(mon + 25200)));
    assert_eq!(at(25200), Some(None));
    assert_eq!(at(53999), Some(None));
    assert_eq!(at(54000), Some(Some(mon + 86400 + 25200)));
    assert_eq!(at(4 * 86400 + 54000), Some(Some(mon + 7 * 86400 + 25200)));
    assert_eq!(
        window(mon - 3600, 1, "00:00", "01:00", "UTC+01:00"),
        Some(None)
    );
    assert_eq!(window(mon, 1, "10:00", "09:00", "UTC+00:00"), None);
    assert_eq!(offset("UTC+14:15"), None);
}
