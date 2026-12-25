//! Exact lookups only. No history, persistence, identity or authorization decisions.
use std::collections::BTreeMap;
use std::sync::Mutex;

type Index = BTreeMap<(u64, u64), (i64, Option<String>)>;
static RECENT: Mutex<Index> = Mutex::new(BTreeMap::new());

pub(super) fn valid(name: &str) -> bool {
    (1..=32).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn update(index: &mut Index, bot: u64, user: u64, at: i64, name: Option<&str>) {
    let mut current = name.filter(|s| valid(s)).map(str::to_ascii_lowercase);
    if let Some((old, prior)) = index.get(&(bot, user)) {
        if *old > at {
            return;
        }
        if *old == at && prior != &current {
            current = None;
        }
    }
    // A username can move between accounts. Equal timestamps are ambiguous.
    if let Some(ref value) = current {
        let mut newer = false;
        for (&(audience, other), (time, alias)) in index.iter_mut() {
            if audience == bot && other != user && alias.as_ref() == Some(value) {
                if *time >= at {
                    newer = true;
                }
                if *time <= at {
                    *alias = None;
                }
            }
        }
        if newer {
            current = None;
        }
    }
    index.insert((bot, user), (at, current));
}

fn prune(index: &mut Index, now: i64) {
    index.retain(|_, (at, _)| now.saturating_sub(*at) <= 300);
}

// Called only after release of a newly committed admission. The closed source
// discards username, so use the same verifier on the same signed input.
pub(crate) fn remember(
    source: &crate::identity::audience::TelegramProviderAdmission,
    raw: &str,
    token: &str,
) {
    let now = source.subject().verified_at().timestamp();
    let Ok(user) = crate::core_ops::telegram_auth::verify_telegram_webapp_init_data(
        raw,
        token,
        now,
        crate::identity::audience::TELEGRAM_PILOT_MAX_AGE_SECONDS,
    ) else {
        return;
    };
    if user.user_id != source.user_id()
        || token
            .split_once(':')
            .and_then(|(id, _)| id.parse::<u64>().ok())
            != Some(source.bot_id())
    {
        return;
    }
    if let Ok(mut index) = RECENT.lock() {
        prune(&mut index, now);
        update(
            &mut index,
            source.bot_id(),
            user.user_id,
            user.auth_date,
            user.username.as_deref(),
        );
    }
}

pub(super) fn lookup(bot: &str, name: &str, now: i64) -> Option<String> {
    let bot = bot.parse::<u64>().ok()?;
    let mut index = RECENT.lock().ok()?;
    prune(&mut index, now);
    index.iter().find_map(|(&(audience, user), (at, alias))| {
        (audience == bot
            && *at <= now
            && alias
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case(name)))
        .then(|| format!("subj-tg-{user}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latest_signed_name_only() {
        let mut map = Index::new();
        update(&mut map, 1, 2, 100, Some("Before"));
        update(&mut map, 1, 2, 110, Some("After"));
        update(&mut map, 1, 2, 101, Some("Before"));
        assert_eq!(map[&(1, 2)].1.as_deref(), Some("after"));
        update(&mut map, 2, 3, 112, Some("after"));
        update(&mut map, 1, 4, 115, Some("after"));
        assert!(map[&(1, 2)].1.is_none() && map[&(2, 3)].1.is_some());
        update(&mut map, 1, 4, 116, None);
        update(&mut map, 1, 4, 115, Some("after"));
        assert!(map[&(1, 4)].1.is_none());
        prune(&mut map, 417);
        assert!(map.is_empty());
    }
}
