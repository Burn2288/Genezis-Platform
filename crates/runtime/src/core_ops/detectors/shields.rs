//! FT R8.5. Scoped CR-18 policies for verified group ingress. A detector
//! can open a review, never mint a permission or submit a Telegram measure.
use super::{
    model::{DetectorCapability::*, DetectorReviewItemRecord, is_valid_opaque_id},
    *,
};
use crate::mfa::MfaState;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use url::Url;

const KEYS: [&str; 8] = [
    "spam", "flood", "language", "phrases", "bots", "links", "ads", "raid",
];
const TRIGGERS: [&str; 8] = [
    "bot",
    "fast",
    "repeat",
    "early_link",
    "burst",
    "rate",
    "violation",
    "declined",
];
const UPDATE: &str = "CR-18.detectors.policy.update.v1";
const READ: &str = "CR-18.detectors.projection.v1";
type Error = DetectorsError;
type Policy = BTreeMap<String, Module>;

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Module {
    enabled: bool,
    level: String,
    reaction: String,
    count: u32,
    seconds: i64,
    repeats: u32,
    duration: i64,
    words: Vec<String>,
    except: Vec<String>,
    subjects: Vec<String>,
    triggers: Vec<String>,
    roles: Vec<String>,
    allow: Vec<String>,
    deny: Vec<String>,
    urls: Vec<String>,
    links: String,
    newcomers: i64,
    confirmed: bool,
}

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Group {
    policy: Policy,
    version: u64,
    samples: Vec<Sample>,
    log: Vec<Value>,
    checks: u64,
    until: i64,
    changed: i64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Sample {
    key: String,
    subject: String,
    at: i64,
    join: bool,
    digest: String,
    #[serde(default)]
    role: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    request_id: String,
    scope: DetectorsWireScope,
    input: Input,
    expected_version: Option<u64>,
    idempotency_key: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    shields: bool,
    resource_id: Option<String>,
    policy: Option<Policy>,
    sample: Option<String>,
    module: Option<String>,
}

fn validate(p: &Policy) -> Result<(), Error> {
    let invalid = || Error::invalid_request("SHIELD_POLICY_INVALID");
    if p.len() != KEYS.len() {
        return Err(invalid());
    }
    for name in KEYS {
        let m = p.get(name).ok_or_else(invalid)?;
        if !matches!(
            m.level.as_str(),
            "watch" | "soft" | "normal" | "strict" | "custom"
        ) || !matches!(
            m.reaction.as_str(),
            "log" | "notify" | "check" | "review" | "warn" | "restrict" | "exclude"
        ) || (matches!(m.reaction.as_str(), "restrict" | "exclude")
            && (!m.confirmed || name == "raid"))
            || !(1..=128).contains(&m.count)
            || (name != "bots" && m.count < 2)
            || (name == "raid" && !matches!(m.reaction.as_str(), "notify" | "review"))
            || !(1..=3600).contains(&m.seconds)
            || !(2..=128).contains(&m.repeats)
            || !(60..=86400).contains(&m.duration)
            || !(0..=86400).contains(&m.newcomers)
            || !matches!(m.links.as_str(), "allow" | "external" | "invite")
            || m.triggers.iter().any(|t| !TRIGGERS.contains(&t.as_str()))
            || m.roles
                .iter()
                .any(|r| !matches!(r.as_str(), "Owner" | "Admin" | "Moderator" | "Member"))
            || m.subjects.iter().any(|v| !is_valid_opaque_id(v))
            || m.allow.iter().chain(&m.deny).any(|v| !valid_domain(v))
            || m.urls.iter().any(|v| http(v).is_none())
            || (m.enabled && matches!(name, "language" | "phrases" | "ads") && m.words.is_empty())
            || (name == "bots"
                && m.enabled
                && (m.triggers.is_empty() || m.count > m.triggers.len() as u32))
        {
            return Err(invalid());
        }
        for list in [
            &m.words,
            &m.except,
            &m.subjects,
            &m.triggers,
            &m.roles,
            &m.allow,
            &m.deny,
            &m.urls,
        ] {
            if list.len() > 64
                || list.iter().collect::<BTreeSet<_>>().len() != list.len()
                || list.iter().any(|s| {
                    s.trim().is_empty() || s.len() > 256 || s.chars().any(char::is_control)
                })
            {
                return Err(invalid());
            }
        }
    }
    Ok(())
}

fn valid_domain(v: &str) -> bool {
    v.contains('.')
        && v.split('.').all(|s| {
            !s.is_empty()
                && s.len() <= 63
                && !s.starts_with('-')
                && !s.ends_with('-')
                && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
}
fn http(s: &str) -> Option<Url> {
    let u = if s.contains("://") {
        Url::parse(s)
    } else {
        Url::parse(&format!("https://{s}"))
    }
    .ok()?;
    (matches!(u.scheme(), "http" | "https")
        && u.host_str()
            .is_some_and(|h| valid_domain(h) || h.starts_with('[')))
    .then_some(u)
}
fn link_matches(m: &Module, url: &Url, new: bool) -> bool {
    let host = url.host_str().unwrap_or("").trim_end_matches('.');
    let matches = |s: &str| {
        host.eq_ignore_ascii_case(s) || host.ends_with(&format!(".{}", s.to_ascii_lowercase()))
    };
    if m.urls.iter().any(|x| http(x).as_ref() == Some(url)) {
        return false;
    }
    if m.deny.iter().any(|d| matches(d)) {
        return true;
    }
    if m.allow.iter().any(|d| matches(d)) {
        return false;
    }
    let telegram = matches("t.me") || matches("telegram.me");
    new || (m.links == "external" && !telegram)
        || (m.links == "invite"
            && telegram
            && (url.path().starts_with("/+") || url.path().starts_with("/joinchat/")))
}
fn content(name: &str, m: &Module, text: &str, urls: &[Url], new: bool) -> Option<String> {
    let normalized = text.to_lowercase();
    if m.except
        .iter()
        .any(|s| normalized.contains(&s.to_lowercase()))
    {
        return None;
    }
    if name == "links" {
        return urls
            .iter()
            .find(|u| link_matches(m, u, new))
            .and_then(|u| u.host_str().map(str::to_owned));
    }
    m.words
        .iter()
        .find(|w| normalized.contains(&w.to_lowercase()))
        .cloned()
}
fn links(text: &str) -> Vec<Url> {
    text.split_whitespace()
        .filter_map(|s| http(s.trim_matches(['(', ')', '<', '>', ',', '!', '.', ';', '"'])))
        .take(64)
        .collect()
}

pub(super) fn dispatch(
    cmd: &str,
    state: &mut MfaState,
    ctx: &DetectorsContext<'_>,
    v: &Value,
) -> Result<DetectorsOutcome, Error> {
    let invalid = || Error::invalid_request("SHIELD_REQUEST_INVALID");
    let req: Request = serde_json::from_value(v.clone()).map_err(|_| invalid())?;
    let (tenant, resource) = req.scope.require_tenant_scope()?;
    if !req.input.shields
        || !is_valid_opaque_id(&req.request_id)
        || !matches!(cmd, UPDATE | READ)
        || resource
            .as_ref()
            .is_some_and(|r| Some(r) != req.input.resource_id.as_ref())
    {
        return Err(invalid());
    }
    let d = &mut state.detectors;
    let allowed = |cap| {
        authz::has_detector_capability(
            &state.authority,
            d,
            &tenant,
            ctx.subject_id,
            cap,
            ctx.now_secs,
        )
    };
    authz::require_session_detector_capability(&state.authority, d, ctx, &tenant, DetectorsRead)?;
    let manage = allowed(DetectorsPolicyManage);
    let protect = allowed(DetectorsProtectionManage);
    let mut groups = BTreeMap::new();
    for r in state.management_ops.resources.values().filter(|r| {
        r.tenant_id == tenant
            && r.resource_type == "GROUP"
            && matches!(r.state.as_str(), "VERIFIED" | "ACTIVE")
    }) {
        groups.insert(r.resource_id.clone(), r.name.clone());
    }
    for r in state.entry.resource_meta.values().filter(|r| {
        r.tenant_id == tenant
            && matches!(
                r.resource_kind.as_str(),
                "BASIC_GROUP" | "DISCUSSION_GROUP" | "SUPERGROUP"
            )
    }) {
        groups
            .entry(r.resource_id.clone())
            .or_insert_with(|| r.resource_id.clone());
    }
    let Some(id) = req
        .input
        .resource_id
        .as_ref()
        .or_else(|| groups.keys().next())
    else {
        if cmd == UPDATE {
            return Err(invalid());
        }
        return Ok(DetectorsOutcome::read_only(wrap_ok(
            &req.request_id,
            json!({"groups":{}}),
            ctx.correlation_id,
        )));
    };
    if !groups.contains_key(id) || !is_valid_opaque_id(id) {
        return Err(Error::not_found("RESOURCE_NOT_FOUND"));
    }
    let key = format!("{}:{tenant}:{id}", tenant.len());
    let empty = Group::default();
    let g = d.shields.get(&key).unwrap_or(&empty);
    if cmd == READ {
        let mut preview = None;
        if let Some(text) = req.input.sample {
            let p = req.input.policy.as_ref().ok_or_else(invalid)?;
            let name = req.input.module.as_deref().ok_or_else(invalid)?;
            if !matches!(name, "links" | "phrases" | "language" | "ads" | "spam")
                || text.len() > 4096
            {
                return Err(invalid());
            }
            validate(p)?;
            preview = content(name, &p[name], &text, &links(&text), false);
        }
        let mut log = g.log.clone();
        for e in &mut log {
            if let Some(r) = e["review"].as_str().and_then(|k| d.review_items.get(k)) {
                e["decision"] = json!(r.decision.as_str());
                e["reason"] = json!(r.decision_reason);
                e["decided"] = json!(r.updated_at_ms);
            }
        }
        let data = json!({"groups":groups,"id":id,"policy":g.policy,"version":g.version,"manage":manage,"protect":protect,
 "state_version":d.version.max(1),"review":allowed(DetectorsReview),"log":log,"checks":g.checks,"until":if g.until>ctx.now_secs{g.until}else{0},"preview":preview});
        return Ok(DetectorsOutcome::read_only(wrap_ok(
            &req.request_id,
            data,
            ctx.correlation_id,
        )));
    }
    let p = req.input.policy.ok_or_else(invalid)?;
    validate(&p)?;
    if req.input.resource_id.is_none() || req.input.sample.is_some() || req.input.module.is_some() {
        return Err(invalid());
    }
    if !manage
        || (!protect
            && ["raid", "bots"]
                .iter()
                .any(|k| g.policy.get(*k).map_or(p[*k].enabled, |m| m != &p[*k])))
    {
        return Err(Error::forbidden("SHIELD_MANAGE_DENIED"));
    }
    let idem = req
        .idempotency_key
        .filter(|v| is_valid_opaque_id(v))
        .ok_or_else(invalid)?;
    let hash = sha256_payload_hex(cmd, &json!([tenant, id, p, req.expected_version]));
    if let Some(prev) = check_idempotency(d, cmd, ctx.subject_id, &idem, &hash)? {
        return Ok(DetectorsOutcome::read_only(wrap_ok(
            &req.request_id,
            prev,
            ctx.correlation_id,
        )));
    }
    if req.expected_version != Some(g.version) {
        return Err(Error::version_conflict("SHIELD_VERSION_CONFLICT"));
    }
    let g = d.shields.entry(key).or_default();
    if !p["raid"].enabled {
        g.until = 0
    }
    g.version += 1;
    g.policy = p;
    g.changed = ctx.now_secs;
    let result = json!({"version":g.version});
    d.version += 1;
    record_commit_receipt(d, cmd, ctx, &tenant, id, d.version);
    push_audit_entry(
        d,
        ctx,
        &tenant,
        id,
        cmd,
        id,
        "UPDATED",
        "Group protection policy".into(),
    );
    store_idempotency(
        d,
        cmd,
        ctx.subject_id,
        &idem,
        hash,
        result.clone(),
        ctx.now_secs,
    );
    Ok(DetectorsOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

fn present(member: &Value) -> bool {
    matches!(
        member["status"].as_str(),
        Some("member" | "administrator" | "creator")
    ) || (member["status"] == "restricted" && member["is_member"] == true)
}

// Called only under the revalidated binding and MFA transaction before ACK.
pub(crate) fn observe(
    state: &mut MfaState,
    tenant: &str,
    id: &str,
    chat: i64,
    epoch: u64,
    row: &Value,
    now: i64,
) {
    let key = format!("{}:{tenant}:{id}", tenant.len());
    if !state.detectors.shields.contains_key(&key) {
        return;
    }
    let Some(update) = row["update_id"].as_u64() else {
        return;
    };
    let join = row.get("chat_member").is_some();
    let item = if join {
        &row["chat_member"]
    } else {
        &row["message"]
    };
    if item["chat"]["id"].as_i64() != Some(chat)
        || chat >= 0
        || !matches!(item["chat"]["type"].as_str(), Some("group" | "supergroup"))
        || item.get("sender_chat").is_some()
        || item.get("via_bot").is_some()
    {
        return;
    }
    let Some(at) = item["date"].as_i64().filter(|&t| t > 0 && t <= now) else {
        return;
    };
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if !crate::core_ops::ft_projects::external_allowed(state, tenant, id, at, now) {
        return;
    }
    let person = if join {
        if present(&item["old_chat_member"])
            || !present(&item["new_chat_member"])
            || item["old_chat_member"]["user"]["id"] != item["new_chat_member"]["user"]["id"]
        {
            return;
        }
        &item["new_chat_member"]["user"]
    } else {
        &item["from"]
    };
    let Some(uid) = person["id"].as_u64().filter(|n| *n > 0) else {
        return;
    };
    let subject = crate::core_ops::telegram_auth::telegram_subject_id(uid);
    let text = item["text"]
        .as_str()
        .or(item["caption"].as_str())
        .unwrap_or("");
    if !join
        && text.is_empty()
        && ![
            "photo",
            "sticker",
            "video",
            "document",
            "audio",
            "voice",
            "animation",
        ]
        .iter()
        .any(|k| item.get(*k).is_some())
    {
        return;
    }
    let mut urls = links(text);
    for field in ["entities", "caption_entities"] {
        for e in item[field].as_array().into_iter().flatten() {
            if e["type"] == "text_link" {
                urls.extend(e["url"].as_str().and_then(http))
            }
        }
    }
    let authority = state
        .authority
        .membership(tenant, &subject)
        .filter(|m| m.status == crate::authority::model::Status::Active);
    let role = authority.map(|m| format!("{:?}", m.role));
    let episode = state
        .entry
        .episodes
        .values()
        .filter(|e| e.tenant_id == tenant && e.resource_id == id && e.subject_id == subject)
        .max_by_key(|e| e.updated_at_secs);
    let declined = episode.is_some_and(|e| e.local_decision.as_str() == "DECLINED");
    let violation = state.moderation.signals.values().any(|s| {
        s.tenant_id == tenant
            && s.resource_id == id
            && s.subject_id == subject
            && s.violation_proved
            && s.observed_at_secs <= at
    });
    let community = state
        .entry
        .resource_meta
        .get(id)
        .filter(|m| m.tenant_id == tenant)
        .and_then(|m| m.community_id.clone())
        .unwrap_or_default();
    let d = &mut state.detectors;
    let Some(g) = d.shields.get_mut(&key) else {
        return;
    };
    let event = format!("{epoch}:{update}");
    if at < g.changed
        || g.samples.iter().any(|s| s.key == event)
        || !g.policy.values().any(|m| m.enabled)
    {
        return;
    }
    let digest = if text.is_empty() {
        String::new()
    } else {
        sha256_message_text_hex(&text.trim().to_lowercase())
    };
    g.samples
        .retain(|s| s.at > at - 86400 && s.key.starts_with(&format!("{epoch}:")));
    g.samples.push(Sample {
        key: event,
        subject: subject.clone(),
        at,
        join,
        digest: digest.clone(),
        role: role.clone(),
    });
    if g.samples.len() > 2048 {
        g.samples.remove(0);
    }
    let joined = g
        .samples
        .iter()
        .rev()
        .find(|s| s.join && s.subject == subject && s.at <= at)
        .map(|s| s.at);
    let mut pending = Vec::new();
    let mut burst = 0;
    for name in KEYS {
        let Some(m) = g.policy.get(name) else {
            continue;
        };
        if !m.enabled
            || m.subjects.contains(&subject)
            || role.as_ref().is_some_and(|r| m.roles.contains(r))
        {
            continue;
        }
        if name == "flood" && !join {
            burst = g
                .samples
                .iter()
                .filter(|s| {
                    !s.join
                        && s.at > at - 10
                        && s.at <= at
                        && !m.subjects.contains(&s.subject)
                        && !s.role.as_ref().is_some_and(|r| m.roles.contains(r))
                })
                .count() as u64;
        }
        let window = g.samples.iter().filter(|s| {
            s.at > at - m.seconds
                && s.at <= at
                && !m.subjects.contains(&s.subject)
                && !s.role.as_ref().is_some_and(|r| m.roles.contains(r))
        });
        let joins = window
            .clone()
            .filter(|s| s.join)
            .map(|s| &s.subject)
            .collect::<BTreeSet<_>>()
            .len() as u32;
        let messages = window.filter(|s| !s.join && s.subject == subject);
        let count = messages.clone().count() as u32;
        let copies = messages
            .filter(|s| !digest.is_empty() && s.digest == digest)
            .count() as u32;
        let mut reasons = vec![];
        let mut facts = Value::Null;
        match name {
            "raid" if join && joins >= m.count && g.until <= at => {
                g.until = at + m.duration;
                reasons.push("burst".to_owned());
            }
            "bots" => {
                g.checks += 1;
                let fast = m.newcomers > 0
                    && !join
                    && joined.is_some_and(|j| at - j <= m.newcomers)
                    && g.samples
                        .iter()
                        .filter(|s| s.subject == subject && !s.join && s.at >= joined.unwrap_or(0))
                        .count()
                        == 1;
                for (label, hit) in [
                    ("bot", person["is_bot"] == true),
                    ("fast", fast),
                    ("repeat", !join && copies >= m.repeats),
                    (
                        "early_link",
                        m.newcomers > 0
                            && !urls.is_empty()
                            && joined.is_some_and(|j| at - j <= m.newcomers),
                    ),
                    ("burst", join && joins >= m.repeats),
                    ("rate", !join && count >= m.repeats),
                    ("violation", violation),
                    ("declined", declined),
                ] {
                    if hit && m.triggers.iter().any(|t| t == label) {
                        reasons.push(label.to_owned())
                    }
                }
                if reasons.len() < m.count as usize {
                    continue;
                }
                facts = json!({"bot":person["is_bot"],"joined":joined,"member":authority.map(|_|true),
   "form":episode.and_then(|e|e.submission_state.as_deref()),"verification":episode.map(|e|e.local_decision.as_str()),
   "messages":count,"copies":copies,"joins":joins,"violation":violation});
            }
            "flood" | "spam" if !join => {
                if count >= m.count {
                    reasons.push("rate".into())
                }
                if copies >= m.repeats {
                    reasons.push("repeat".into())
                }
                if name == "spam" {
                    reasons.extend(content(name, m, text, &urls, false))
                }
            }
            "links" | "language" | "phrases" | "ads" if !join => reasons.extend(content(
                name,
                m,
                text,
                &urls,
                m.newcomers > 0 && joined.is_some_and(|j| at - j <= m.newcomers),
            )),
            _ => {}
        }
        if reasons.is_empty() {
            continue;
        }
        let group = name == "raid";
        let action = if g.until > at && m.reaction == "log" {
            "notify"
        } else {
            &m.reaction
        };
        pending.push((name, reasons, action.to_owned(), m.duration, facts, group));
    }
    // F-21 may only contribute a published, review-only, group-scoped
    // rising edge. It must never accuse the last message author.
    if !community.is_empty() {
        let n = burst;
        if (6..=128).contains(&n) {
            for (rule, version) in
                super::group_burst::published(&state.rule_editor, tenant, &community, id, n)
            {
                pending.push((
                    "flood",
                    vec![format!("F-21 {rule} v{version} · {n}")],
                    "review".into(),
                    0,
                    Value::Null,
                    true,
                ));
            }
        }
    }
    for (name, reasons, action, duration, facts, group) in pending {
        let review = if action != "log" {
            let rid = fresh_id(d, "review-shield");
            d.review_items.insert(
                rid.clone(),
                DetectorReviewItemRecord {
                    review_item_id: rid.clone(),
                    tenant_id: tenant.into(),
                    resource_id: id.into(),
                    community_id: community.clone(),
                    subject_id: if group {
                        String::new()
                    } else {
                        subject.clone()
                    },
                    version: 1,
                    source_kind: format!("SHIELD_{}", name.to_uppercase()),
                    policy_id: format!("shield-{name}"),
                    action_intent: action.to_uppercase(),
                    matched_token_or_domain: reasons.first().cloned(),
                    created_at_ms: at * 1000,
                    updated_at_ms: at * 1000,
                    ..Default::default()
                },
            );
            Some(rid)
        } else {
            None
        };
        let g = d.shields.get_mut(&key).expect("observed group");
        g.log.push(json!({"at":at,"module":name,"subject":if group{None}else{Some(&subject)},"reasons":reasons,
 "action":action,"duration":duration,"facts":facts,"review":review,"version":g.version}));
        if g.log.len() > 200 {
            g.log.remove(0);
        }
    }
    d.version = d.version.saturating_add(1);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn policies() -> Policy {
        KEYS.into_iter()
            .map(|k| {
                (
                    k.to_owned(),
                    Module {
                        enabled: true,
                        level: "watch".into(),
                        reaction: "notify".into(),
                        count: if k == "bots" { 1 } else { 2 },
                        seconds: 10,
                        repeats: 2,
                        duration: 60,
                        words: vec!["testword".into()],
                        links: "external".into(),
                        triggers: vec!["repeat".into(), "bot".into()],
                        ..Default::default()
                    },
                )
            })
            .collect()
    }
    #[test]
    fn preview_and_safety() {
        let mut p = policies();
        assert!(validate(&p).is_ok());
        let m = p.get_mut("links").unwrap();
        m.allow.push("allowed.example".into());
        m.deny.push("deny.allowed.example".into());
        m.urls.push("https://deny.allowed.example/safe".into());
        for (u, hit) in [
            ("https://allowed.example/x", false),
            ("https://notallowed.example/x", true),
            ("https://deny.allowed.example/safe", false),
            ("https://deny.allowed.example", true),
            ("https://allowed.example@other.example", true),
        ] {
            assert_eq!(content("links", m, u, &links(u), false).is_some(), hit)
        }
        m.links = "invite".into();
        assert!(link_matches(m, &http("https://t.me/+code").unwrap(), false));
        assert!(!link_matches(m, &http("https://t.me/news").unwrap(), false));
        p.get_mut("bots").unwrap().reaction = "exclude".into();
        assert!(validate(&p).is_err());
    }
    #[test]
    fn shield_exclusions_and_unknown_history() {
        let mut state = MfaState::default();
        let mut p = policies();
        for m in p.values_mut() {
            m.enabled = false
        }
        let bot = p.get_mut("bots").unwrap();
        bot.enabled = true;
        bot.subjects.push("subj-tg-11".into());
        state.detectors.shields.insert(
            "1:t:r".into(),
            Group {
                policy: p,
                ..Default::default()
            },
        );
        for (id, flag) in [(10, false), (11, true), (12, true)] {
            let row = json!({"update_id":id,"message":{"chat":{"id":-1,"type":"group"},"date":100,"from":{"id":id,"is_bot":flag},"text":"hello"}});
            observe(&mut state, "t", "r", -1, 1, &row, 100);
        }
        let g = &state.detectors.shields["1:t:r"];
        assert_eq!(g.checks, 2);
        assert_eq!(g.log.len(), 1);
        assert_eq!(g.log[0]["subject"], "subj-tg-12");
        assert!(g.log[0]["facts"]["joined"].is_null());
    }
    #[test]
    fn scoped_ingress_and_cas() {
        use crate::core_ops::{
            browser_session::ensure_synthetic_dev25_fixtures, entry::model::RESOURCE_ALPHA_PRIMARY,
        };
        let mut state = MfaState::default();
        let _ = ensure_synthetic_dev25_fixtures(&mut state);
        let now = model::DEV35_SEED_TS_SECS + 10;
        let id = RESOURCE_ALPHA_PRIMARY;
        let tenant = "proj-alpha";
        let mut ctx = DetectorsContext {
            subject_id: "subj-dev25-owner",
            session_id: "test",
            session_purpose: "STANDARD",
            session_expires_at_secs: now + 100,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "test",
            now_secs: now,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        };
        let mut req = json!({"request_id":"test","scope":{"kind":"TENANT","tenant_id":tenant},"input":{"shields":true,"resource_id":id,"policy":policies()},"expected_version":0,"idempotency_key":"first"});
        assert!(dispatch(UPDATE, &mut state, &ctx, &req).unwrap().mutated);
        assert!(!dispatch(UPDATE, &mut state, &ctx, &req).unwrap().mutated);
        req["idempotency_key"] = json!("second");
        assert!(dispatch(UPDATE, &mut state, &ctx, &req).is_err());
        ctx.subject_id = "subj-dev25-mod";
        req["expected_version"] = json!(1);
        assert!(dispatch(UPDATE, &mut state, &ctx, &req).is_err());
        for uid in [1, 2] {
            let row = json!({"update_id":uid,"chat_member":{"chat":{"id":-5,"type":"group"},"date":now,"old_chat_member":{"user":{"id":uid},"status":"left"},"new_chat_member":{"user":{"id":uid,"is_bot":false},"status":"member"}}});
            observe(&mut state, tenant, id, -5, 1, &row, now);
        }
        for seq in [3, 3, 4] {
            let row = json!({"update_id":seq,"message":{"chat":{"id":-5,"type":"group"},"date":now,"from":{"id":2,"is_bot":false},"text":"https://other.example/x"}});
            observe(&mut state, tenant, id, -5, 1, &row, now);
        }
        let g = state.detectors.shields.values().next().unwrap();
        assert_eq!(g.checks, 4);
        assert_eq!(g.until, now + 60);
        for k in ["bots", "flood", "raid", "links"] {
            assert!(g.log.iter().any(|x| x["module"] == k))
        }
        assert_eq!(g.log.iter().filter(|x| x["module"] == "bots").count(), 1);
        assert_eq!(serde_json::from_value::<Group>(json!(g)).unwrap(), *g);
        let projection = json!({"request_id":"read","scope":{"tenant_id":tenant},"input":{"shields":true,"resource_id":id}});
        let got = dispatch(READ, &mut state, &ctx, &projection).unwrap();
        assert_eq!(got.envelope["result"]["checks"], 4);
        ctx.now_secs += 60;
        assert_eq!(
            dispatch(READ, &mut state, &ctx, &projection)
                .unwrap()
                .envelope["result"]["until"],
            0
        );
        let mut foreign = projection.clone();
        foreign["input"]["resource_id"] = json!("other");
        assert!(dispatch(READ, &mut state, &ctx, &foreign).is_err());
        let before = state.detectors.clone();
        let mut preview = projection;
        preview["input"]["policy"] = json!(policies());
        preview["input"]["sample"] = json!("testWORD");
        preview["input"]["module"] = json!("phrases");
        assert_eq!(
            dispatch(READ, &mut state, &ctx, &preview).unwrap().envelope["result"]["preview"],
            "testword"
        );
        assert_eq!(before, state.detectors);
    }
}
