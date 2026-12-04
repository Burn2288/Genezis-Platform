//! Canonical closed RuleSpec DATA. IDs are selectors, never server authority.
use genezis_contracts::PositiveInteger;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;
use std::{collections::BTreeMap, str::FromStr};

/// Exact unbounded positive rule version; no float conversion or physical cast.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RuleVersion(PositiveInteger);
impl RuleVersion {
    pub(crate) fn canonical(&self) -> String {
        self.0.to_string()
    }
}
impl std::fmt::Display for RuleVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl<'de> Deserialize<'de> for RuleVersion {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = Box::<RawValue>::deserialize(d)?;
        PositiveInteger::from_str(raw.get())
            .map(Self)
            .map_err(serde::de::Error::custom)
    }
}
impl Serialize for RuleVersion {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        RawValue::from_string(self.canonical())
            .map_err(serde::ser::Error::custom)?
            .serialize(s)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum Trigger {
    Message,
    JoinObserved,
    ModerationFact,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum TextField {
    #[serde(rename = "event.type")]
    EventType,
    #[serde(rename = "event.text")]
    EventText,
    #[serde(rename = "event.contentType")]
    EventContentType,
    #[serde(rename = "fact.kind")]
    FactKind,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum Field {
    #[serde(rename = "event.type")]
    EventType,
    #[serde(rename = "event.text")]
    EventText,
    #[serde(rename = "event.contentType")]
    EventContentType,
    #[serde(rename = "fact.kind")]
    FactKind,
    #[serde(rename = "subject.isNewcomer")]
    SubjectIsNewcomer,
    #[serde(rename = "fact.notificationEligible")]
    FactNotificationEligible,
    #[serde(rename = "subject.isBot")]
    SubjectIsBot,
    #[serde(rename = "fact.count")]
    FactCount,
}
impl From<TextField> for Field {
    fn from(f: TextField) -> Self {
        match f {
            TextField::EventType => Self::EventType,
            TextField::EventText => Self::EventText,
            TextField::EventContentType => Self::EventContentType,
            TextField::FactKind => Self::FactKind,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum CountField {
    #[serde(rename = "fact.count")]
    FactCount,
}
/// Eq remains type checked by syntax; numbers are exact, bounded and never text.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub(crate) enum Scalar {
    Text(String),
    Bool(bool),
    Count(u16),
}
impl<'de> Deserialize<'de> for Scalar {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = Box::<RawValue>::deserialize(d)?;
        let raw = raw.get();
        if raw.starts_with('"') {
            return serde_json::from_str(raw)
                .map(Self::Text)
                .map_err(serde::de::Error::custom);
        }
        if raw == "true" || raw == "false" {
            return Ok(Self::Bool(raw == "true"));
        }
        exact_integer(raw, 128)
            .map(|n| Self::Count(n as u16))
            .map_err(serde::de::Error::custom)
    }
}
/// Exact schema-bounded JSON integer, including decimal/exponent notation.
/// No float rounding; power expansion is bounded to at most 20 digits.
fn exact_integer(raw: &str, max: u64) -> Result<u64, &'static str> {
    if raw.is_empty() || !matches!(raw.as_bytes()[0], b'-' | b'0'..=b'9') {
        return Err("integer required");
    }
    let negative = raw.starts_with('-');
    let raw = raw.strip_prefix('-').unwrap_or(raw);
    let (mantissa, exponent) = raw.split_once(['e', 'E']).unwrap_or((raw, "0"));
    let fraction = mantissa.split_once('.').map_or(0, |(_, s)| s.len());
    let mut digits = mantissa.replace('.', "");
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err("integer required");
    }
    if digits.bytes().all(|b| b == b'0') {
        return Ok(0);
    }
    if negative {
        return Err("nonnegative integer required");
    }
    let exp = exponent
        .parse::<i64>()
        .map_err(|_| "integer out of bounds")?;
    let scale = exp
        .checked_sub(fraction as i64)
        .ok_or("integer out of bounds")?;
    digits = digits.trim_start_matches('0').to_owned();
    if scale < 0 {
        let remove = scale.unsigned_abs();
        if remove > digits.len() as u64
            || !digits[digits.len() - remove as usize..]
                .bytes()
                .all(|b| b == b'0')
        {
            return Err("integer required");
        }
        digits.truncate(digits.len() - remove as usize);
    } else {
        if scale > 20 || digits.len() as u64 + scale as u64 > 20 {
            return Err("integer out of bounds");
        }
        digits.extend(std::iter::repeat('0').take(scale as usize));
    }
    let value = digits.parse::<u64>().map_err(|_| "integer out of bounds")?;
    if value > max {
        return Err("integer out of bounds");
    }
    Ok(value)
}
fn priority<'de, D: Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let raw = Box::<RawValue>::deserialize(d)?;
    exact_integer(raw.get(), 1000)
        .map(|n| n as u16)
        .map_err(serde::de::Error::custom)
}
fn limits_version<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let raw = Box::<RawValue>::deserialize(d)?;
    match exact_integer(raw.get(), 2) {
        Ok(2) => Ok(2),
        _ => Err(serde::de::Error::custom("limitsVersion must be 2")),
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum Predicate {
    Eq {
        field: Field,
        value: Scalar,
    },
    Contains {
        field: TextField,
        value: String,
    },
    Regex {
        field: TextField,
        value: String,
    },
    In {
        field: TextField,
        value: Vec<String>,
    },
    Gt {
        field: CountField,
        value: u16,
    },
    Gte {
        field: CountField,
        value: u16,
    },
    Lt {
        field: CountField,
        value: u16,
    },
    Lte {
        field: CountField,
        value: u16,
    },
    All {
        args: Vec<Predicate>,
    },
    Any {
        args: Vec<Predicate>,
    },
    Not {
        arg: Box<Predicate>,
    },
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum RestrictionDimension {
    #[serde(rename = "sendMessages")]
    SendMessages,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum RuleAction {
    Warn,
    Review,
    Restrict {
        #[serde(rename = "durationSeconds")]
        duration_seconds: u32,
        dimension: RestrictionDimension,
    },
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RuleSpec {
    pub(crate) rule_id: String,
    pub(crate) tenant_id: String,
    pub(crate) resource_id: String,
    pub(crate) version: RuleVersion,
    pub(crate) enabled: bool,
    pub(crate) trigger: Trigger,
    pub(crate) predicate: Predicate,
    pub(crate) actions: Vec<RuleAction>,
    #[serde(deserialize_with = "limits_version")]
    pub(crate) limits_version: u8,
    #[serde(default, deserialize_with = "priority")]
    pub(crate) priority: u16,
}
/// Immutable version snapshots; S4 owns current-authorized save/CAS/read wiring.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedRule {
    pub(crate) spec: RuleSpec,
    pub(crate) saved_at: i64,
}
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct RuleState {
    pub(crate) records: BTreeMap<String, SavedRule>,
}

// RawValue preserves exact numeric lexemes. A single closed struct rejects
// duplicate/extra fields BEFORE dispatch to typed variants, without Value/f64.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PredicateWire {
    op: String,
    #[serde(default, deserialize_with = "present")]
    field: Option<Box<RawValue>>,
    #[serde(default, deserialize_with = "present")]
    value: Option<Box<RawValue>>,
    #[serde(default, deserialize_with = "present")]
    args: Option<Box<RawValue>>,
    #[serde(default, deserialize_with = "present")]
    arg: Option<Box<RawValue>>,
}
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Box<RawValue>>, D::Error> {
    Box::<RawValue>::deserialize(d).map(Some)
}
fn wire<T: serde::de::DeserializeOwned>(raw: Option<Box<RawValue>>) -> Result<T, String> {
    let raw = raw.ok_or_else(|| "missing predicate field".to_owned())?;
    serde_json::from_str(raw.get()).map_err(|_| "invalid predicate type".to_owned())
}
impl<'de> Deserialize<'de> for Predicate {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let w = PredicateWire::deserialize(d)?;
        let error = |s: &str| serde::de::Error::custom(s);
        if matches!(w.op.as_str(), "all" | "any") {
            if w.field.is_some() || w.value.is_some() || w.arg.is_some() {
                return Err(error("unexpected logical property"));
            }
            let args = wire(w.args).map_err(error_string::<D::Error>)?;
            return Ok(if w.op == "all" {
                Self::All { args }
            } else {
                Self::Any { args }
            });
        }
        if w.op == "not" {
            if w.field.is_some() || w.value.is_some() || w.args.is_some() {
                return Err(error("unexpected not property"));
            }
            return Ok(Self::Not {
                arg: wire(w.arg).map_err(error_string::<D::Error>)?,
            });
        }
        if w.args.is_some() || w.arg.is_some() {
            return Err(error("unexpected leaf property"));
        }
        let p = match w.op.as_str() {
            "eq" => Self::Eq {
                field: wire(w.field).map_err(error_string::<D::Error>)?,
                value: wire(w.value).map_err(error_string::<D::Error>)?,
            },
            "contains" => Self::Contains {
                field: wire(w.field).map_err(error_string::<D::Error>)?,
                value: wire(w.value).map_err(error_string::<D::Error>)?,
            },
            "regex" => Self::Regex {
                field: wire(w.field).map_err(error_string::<D::Error>)?,
                value: wire(w.value).map_err(error_string::<D::Error>)?,
            },
            "in" => Self::In {
                field: wire(w.field).map_err(error_string::<D::Error>)?,
                value: wire(w.value).map_err(error_string::<D::Error>)?,
            },
            "gt" | "gte" | "lt" | "lte" => {
                let field = wire(w.field).map_err(error_string::<D::Error>)?;
                let raw = w.value.ok_or_else(|| error("missing value"))?;
                let value = exact_integer(raw.get(), 128).map_err(error)? as u16;
                match w.op.as_str() {
                    "gt" => Self::Gt { field, value },
                    "gte" => Self::Gte { field, value },
                    "lt" => Self::Lt { field, value },
                    _ => Self::Lte { field, value },
                }
            }
            _ => return Err(error("unsupported operator")),
        };
        Ok(p)
    }
}
fn error_string<E: serde::de::Error>(s: String) -> E {
    E::custom(s)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ActionWire {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default, deserialize_with = "present")]
    duration_seconds: Option<Box<RawValue>>,
    #[serde(default, deserialize_with = "present")]
    dimension: Option<Box<RawValue>>,
}
impl<'de> Deserialize<'de> for RuleAction {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let w = ActionWire::deserialize(d)?;
        let error = |s: &str| serde::de::Error::custom(s);
        match w.kind.as_str() {
            "warn" | "review" => {
                if w.duration_seconds.is_some() || w.dimension.is_some() {
                    return Err(error("unexpected action property"));
                }
                Ok(if w.kind == "warn" {
                    Self::Warn
                } else {
                    Self::Review
                })
            }
            "restrict" => {
                let duration = w
                    .duration_seconds
                    .ok_or_else(|| error("missing durationSeconds"))?;
                let duration_seconds =
                    exact_integer(duration.get(), 2592000).map_err(error)? as u32;
                let dimension = wire(w.dimension).map_err(error_string::<D::Error>)?;
                Ok(Self::Restrict {
                    duration_seconds,
                    dimension,
                })
            }
            _ => Err(error("unsupported action")),
        }
    }
}
