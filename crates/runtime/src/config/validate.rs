use super::parse::Node;
use super::{ConfigError, ConfigErrorCode as Code, StaticConfig};
use genezis_contracts::{OpaqueId, PositiveInteger};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
enum Rule {
    Id,
    Text(usize, usize),
    Choice(&'static [&'static str]),
    Integer(u64, u64),
    PositiveInteger,
    Boolean,
    True,
    Digest,
    Absolute,
    Secret(bool),
    Origin,
    OpOrigin,
    Origins,
    RpId,
    Retry,
}
struct Spec {
    name: &'static str,
    required: bool,
    rule: Rule,
    default: Option<&'static str>,
}
// Exact deployment-config field surface/defaults from frozen D2 source13e7d64.
const SPECS: &[Spec] = &[
    Spec {
        name: "deployment_id",
        required: true,
        rule: Rule::Id,
        default: None,
    },
    Spec {
        name: "region_id",
        required: true,
        rule: Rule::Id,
        default: None,
    },
    Spec {
        name: "config_version",
        required: true,
        rule: Rule::PositiveInteger,
        default: None,
    },
    Spec {
        name: "environment",
        required: true,
        rule: Rule::Choice(&["synthetic", "pilot"]),
        default: None,
    },
    Spec {
        name: "process_mode",
        required: true,
        rule: Rule::Choice(&["ingress", "worker", "all"]),
        default: None,
    },
    Spec {
        name: "database_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "secrets_root",
        required: true,
        rule: Rule::Absolute,
        default: None,
    },
    Spec {
        name: "public_origin",
        required: true,
        rule: Rule::Origin,
        default: None,
    },
    Spec {
        name: "assets_dir",
        required: true,
        rule: Rule::Absolute,
        default: None,
    },
    Spec {
        name: "migration_dir",
        required: true,
        rule: Rule::Absolute,
        default: None,
    },
    Spec {
        name: "ingress_bind",
        required: false,
        rule: Rule::Text(0, usize::MAX),
        default: Some("\"127.0.0.1:8080\""),
    },
    Spec {
        name: "health_bind",
        required: false,
        rule: Rule::Choice(&["127.0.0.1:8081"]),
        default: Some("\"127.0.0.1:8081\""),
    },
    Spec {
        name: "external_effects_enabled",
        required: false,
        rule: Rule::Boolean,
        default: Some("false"),
    },
    Spec {
        name: "audit_required",
        required: false,
        rule: Rule::True,
        default: Some("true"),
    },
    Spec {
        name: "queue_per_tenant",
        required: false,
        rule: Rule::Integer(1, 100000),
        default: Some("1000"),
    },
    Spec {
        name: "worker_concurrency",
        required: false,
        rule: Rule::Integer(1, 16),
        default: Some("4"),
    },
    Spec {
        name: "ingress_max_bytes",
        required: false,
        rule: Rule::Integer(1024, 65536),
        default: Some("65536"),
    },
    Spec {
        name: "max_attempts",
        required: false,
        rule: Rule::Integer(1, 10),
        default: Some("5"),
    },
    Spec {
        name: "log_level",
        required: false,
        rule: Rule::Choice(&["INFO", "WARN", "ERROR"]),
        default: Some("\"INFO\""),
    },
    Spec {
        name: "operations_profile",
        required: false,
        rule: Rule::Choice(&["OPS-DAILY-UTC-1"]),
        default: Some("\"OPS-DAILY-UTC-1\""),
    },
    Spec {
        name: "provider_id",
        required: false,
        rule: Rule::Id,
        default: None,
    },
    Spec {
        name: "operator_id",
        required: false,
        rule: Rule::Id,
        default: None,
    },
    Spec {
        name: "tls_certificate_ref",
        required: false,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "tls_key_ref",
        required: false,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "allowed_browser_origins",
        required: true,
        rule: Rule::Origins,
        default: None,
    },
    Spec {
        name: "webauthn_rp_id",
        required: true,
        rule: Rule::RpId,
        default: None,
    },
    Spec {
        name: "trusted_issuer_registry_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "trusted_reviewer_registry_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "retry_profile",
        required: false,
        rule: Rule::Choice(&["RETRY-INDEXED-1"]),
        default: Some("\"RETRY-INDEXED-1\""),
    },
    Spec {
        name: "retry_seconds",
        required: false,
        rule: Rule::Retry,
        default: Some("[1,5,30,120,600]"),
    },
    Spec {
        name: "custody_connection_descriptor_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "op_public_origin",
        required: true,
        rule: Rule::OpOrigin,
        default: None,
    },
    Spec {
        name: "op_bind",
        required: true,
        rule: Rule::Text(3, 128),
        default: None,
    },
    Spec {
        name: "op_tls_certificate_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "op_tls_key_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "op_trust_bundle_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "op_trust_anchors_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "op_provider_client_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "op_broker_signing_key_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "op_session_hash_key_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "op_session_hash_key_version",
        required: true,
        rule: Rule::PositiveInteger,
        default: None,
    },
    Spec {
        name: "recovery_profile_ref",
        required: true,
        rule: Rule::Secret(true),
        default: None,
    },
    Spec {
        name: "recovery_policy_ref",
        required: true,
        rule: Rule::Secret(true),
        default: None,
    },
    Spec {
        name: "entitlement_policy_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "entitlement_policy_sha256",
        required: true,
        rule: Rule::Digest,
        default: None,
    },
    Spec {
        name: "trusted_reviewer_registry_sha256",
        required: true,
        rule: Rule::Digest,
        default: None,
    },
    Spec {
        name: "session_credential_hash_key_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "session_credential_hash_key_version",
        required: true,
        rule: Rule::PositiveInteger,
        default: None,
    },
    Spec {
        name: "campaign_mapping_ref",
        required: false,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "campaign_mapping_sha256",
        required: false,
        rule: Rule::Digest,
        default: None,
    },
    Spec {
        name: "bootstrap_telegram_policy_ref",
        required: true,
        rule: Rule::Secret(false),
        default: None,
    },
    Spec {
        name: "bootstrap_telegram_policy_sha256",
        required: true,
        rule: Rule::Digest,
        default: None,
    },
];

fn error(code: Code, name: &'static str) -> ConfigError {
    ConfigError::new(code, Some(name))
}
fn text(node: Node, name: &'static str) -> Result<String, ConfigError> {
    match node {
        Node::String(s) => Ok(s),
        _ => Err(error(Code::WrongType, name)),
    }
}

/// Decimal/exponent syntax is interpreted exactly, never through f64 rounding.
/// Used only for schema-bounded fields. Unbounded version fields use PositiveInteger.
fn integer(raw: &str, name: &'static str) -> Result<u64, ConfigError> {
    let negative = raw.starts_with('-');
    let raw = raw.trim_start_matches('-');
    let (mantissa, exp) = raw.split_once(['e', 'E']).unwrap_or((raw, "0"));
    let fraction = mantissa.split_once('.').map_or(0, |(_, s)| s.len());
    let mut digits = mantissa.replace('.', "");
    if digits.bytes().all(|b| b == b'0') {
        return Ok(0);
    }
    if negative {
        return Err(error(Code::InvalidValue, name));
    }
    let exponent = exp.parse::<i64>().map_err(|_| {
        error(
            if exp.starts_with('-') {
                Code::WrongType
            } else {
                Code::UnrepresentableInteger
            },
            name,
        )
    })?;
    let scale = exponent
        .checked_sub(fraction as i64)
        .ok_or_else(|| error(Code::WrongType, name))?;
    digits = digits.trim_start_matches('0').to_owned();
    if scale < 0 {
        let remove = scale.unsigned_abs();
        if remove > digits.len() as u64
            || !digits[digits.len() - remove as usize..]
                .bytes()
                .all(|b| b == b'0')
        {
            return Err(error(Code::WrongType, name));
        }
        digits.truncate(digits.len() - remove as usize);
    } else {
        if scale > 20 || digits.len() as u64 + scale as u64 > 20 {
            return Err(error(Code::UnrepresentableInteger, name));
        }
        digits.extend(std::iter::repeat('0').take(scale as usize));
    }
    digits
        .parse::<u64>()
        .map_err(|_| error(Code::UnrepresentableInteger, name))
}
fn number(node: Node, name: &'static str) -> Result<u64, ConfigError> {
    match node {
        Node::Number(n) => integer(&n, name),
        _ => Err(error(Code::WrongType, name)),
    }
}
fn secret_ref(s: &str, recovery: bool) -> bool {
    let Some(rest) = s.strip_prefix("file:///") else {
        return false;
    };
    let Some((key, version)) = rest.split_once("?version=") else {
        return false;
    };
    if version.is_empty()
        || !matches!(version.as_bytes()[0], b'1'..=b'9')
        || !version.bytes().all(|b| b.is_ascii_digit())
    {
        return false;
    }
    if recovery {
        s.len() <= 256
            && version.len() <= 16
            && !key.is_empty()
            && key.split('/').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            })
    } else {
        (1..=128).contains(&key.len())
            && key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    }
}
fn reg_name(s: &str) -> Option<String> {
    if s.is_empty() {
        return None;
    }
    let mut i = 0;
    let b = s.as_bytes();
    let mut normalized = String::new();
    while i < b.len() {
        let c = b[i];
        if c == b'%' {
            if i + 2 >= b.len() || !b[i + 1].is_ascii_hexdigit() || !b[i + 2].is_ascii_hexdigit() {
                return None;
            }
            let byte = u8::from_str_radix(&s[i + 1..i + 3], 16).ok()?;
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                normalized.push((byte as char).to_ascii_lowercase());
            } else {
                normalized.push_str(&s[i..i + 3].to_ascii_lowercase());
            }
            i += 3;
        } else if c.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=".contains(&c) {
            normalized.push((c as char).to_ascii_lowercase());
            i += 1;
        } else {
            return None;
        }
    }
    Some(normalized)
}
fn authority(input: &str, default_port: Option<u16>) -> Option<(String, u16)> {
    let (host, port) = if input.starts_with('[') {
        let close = input.find(']')?;
        let ip = input[1..close].parse::<std::net::Ipv6Addr>().ok()?;
        let rest = &input[close + 1..];
        let port = if rest.is_empty() {
            None
        } else {
            Some(rest.strip_prefix(':')?)
        };
        (ip.to_string(), port)
    } else {
        let (host, port) = input
            .split_once(':')
            .map_or((input, None), |(h, p)| (h, Some(p)));
        (reg_name(host)?, port)
    };
    let port = match port {
        Some("") | None => default_port?,
        Some(s) if s.bytes().all(|b| b.is_ascii_digit()) => s.parse::<u16>().ok()?,
        _ => return None,
    };
    Some((host, port))
}
fn origin(s: &str) -> Option<url::Url> {
    // Guard the RAW string before WHATWG normalization: normalization must never
    // erase a forbidden path/query/fragment/userinfo, whitespace or backslash.
    let (scheme, authority) = s.split_once("://")?;
    if !matches!(scheme, "http" | "https")
        || authority.is_empty()
        || !s.is_ascii()
        || authority
            .bytes()
            .any(|b| b <= b' ' || b == 0x7f || matches!(b, b'/' | b'?' | b'#' | b'@' | b'\\'))
    {
        return None;
    }
    let bytes = authority.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len()
                || !bytes[i + 1].is_ascii_hexdigit()
                || !bytes[i + 2].is_ascii_hexdigit()
            {
                return None;
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    let parsed = url::Url::parse(s).ok()?;
    if parsed.host().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || parsed.path() != "/"
    {
        return None;
    }
    Some(parsed)
}
fn op_origin(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://") else {
        return false;
    };
    let (host, port) = rest
        .split_once(':')
        .map_or((rest, None), |(h, p)| (h, Some(p)));
    !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        && port.map_or(true, |p| {
            !p.is_empty()
                && p.len() <= 5
                && matches!(p.as_bytes()[0], b'1'..=b'9')
                && p.bytes().all(|b| b.is_ascii_digit())
        })
        && origin(s).is_some()
}

fn field(spec: &Spec, node: Node) -> Result<Value, ConfigError> {
    let n = spec.name;
    match spec.rule {
        Rule::Integer(min, max) => {
            let i = number(node, n)?;
            if i < min || i > max {
                return Err(error(Code::InvalidValue, n));
            }
            Ok(i.into())
        }
        Rule::Boolean | Rule::True => match node {
            Node::Bool(b) if !matches!(spec.rule, Rule::True) || b => Ok(b.into()),
            Node::Bool(_) => Err(error(Code::InvalidValue, n)),
            _ => Err(error(Code::WrongType, n)),
        },
        Rule::Origins => {
            let Node::Array(values) = node else {
                return Err(error(Code::WrongType, n));
            };
            if !(1..=16).contains(&values.len()) {
                return Err(error(Code::InvalidValue, n));
            }
            let mut seen = BTreeSet::new();
            let mut result = Vec::new();
            for value in values {
                let s = text(value, n)?;
                if origin(&s).is_none() || !seen.insert(s.clone()) {
                    return Err(error(Code::InvalidValue, n));
                }
                result.push(s.into());
            }
            Ok(Value::Array(result))
        }
        Rule::Retry => {
            let Node::Array(values) = node else {
                return Err(error(Code::WrongType, n));
            };
            if values.len() != 5 {
                return Err(error(Code::InvalidValue, n));
            }
            for (value, want) in values.into_iter().zip([1, 5, 30, 120, 600]) {
                if number(value, n)? != want {
                    return Err(error(Code::InvalidValue, n));
                }
            }
            Ok(serde_json::json!([1, 5, 30, 120, 600]))
        }
        rule => {
            let s = text(node, n)?;
            let valid = match rule {
                Rule::Id => serde_json::from_value::<OpaqueId>(s.clone().into()).is_ok(),
                Rule::Text(min, max) => (min..=max).contains(&s.chars().count()),
                Rule::Choice(choices) => choices.contains(&s.as_str()),
                Rule::Digest => {
                    s.len() == 64
                        && s.bytes()
                            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
                }
                Rule::Absolute => s.starts_with('/'),
                Rule::Secret(recovery) => secret_ref(&s, recovery),
                Rule::Origin => origin(&s).is_some(),
                Rule::OpOrigin => op_origin(&s),
                Rule::RpId => {
                    (1..=253).contains(&s.len())
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
                }
                _ => unreachable!(),
            };
            if !valid {
                return Err(error(Code::InvalidValue, n));
            }
            Ok(s.into())
        }
    }
}

pub(super) fn validate(root: Node) -> Result<StaticConfig, ConfigError> {
    let Node::Object(mut input) = root else {
        return Err(ConfigError::new(Code::WrongType, None));
    };
    if input.keys().any(|key| !SPECS.iter().any(|s| s.name == key)) {
        return Err(ConfigError::new(Code::UnknownField, None));
    }
    let mut values = Map::new();
    let mut defaulted = BTreeSet::new();
    let mut versions = std::collections::BTreeMap::new();
    for spec in SPECS {
        if let Some(node) = input.remove(spec.name) {
            if matches!(spec.rule, Rule::PositiveInteger) {
                let Node::Number(raw) = node else {
                    return Err(error(Code::WrongType, spec.name));
                };
                let integer = raw
                    .parse::<PositiveInteger>()
                    .map_err(|_| error(Code::InvalidValue, spec.name))?;
                versions.insert(spec.name, integer);
            } else {
                values.insert(spec.name.to_owned(), field(spec, node)?);
            }
        } else if let Some(default) = spec.default {
            values.insert(
                spec.name.to_owned(),
                serde_json::from_str(default).expect("fixed schema default"),
            );
            defaulted.insert(spec.name);
        } else if spec.required {
            return Err(error(Code::MissingField, spec.name));
        }
    }
    let string = |name: &str| values[name].as_str().expect("validated field");
    if string("environment") == "synthetic" {
        if values["external_effects_enabled"] != false
            || string("public_origin") != "http://127.0.0.1:8080"
        {
            return Err(error(Code::StaticConstraint, "environment"));
        }
    } else {
        for required in [
            "provider_id",
            "operator_id",
            "tls_certificate_ref",
            "tls_key_ref",
        ] {
            if !values.contains_key(required) {
                return Err(error(Code::MissingField, required));
            }
        }
        if origin(string("public_origin")).unwrap().scheme() != "https"
            || values["allowed_browser_origins"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| origin(v.as_str().unwrap()).unwrap().scheme() != "https")
        {
            return Err(error(Code::StaticConstraint, "public_origin"));
        }
    }
    if values.contains_key("campaign_mapping_ref") != values.contains_key("campaign_mapping_sha256")
    {
        return Err(error(
            Code::MissingField,
            if values.contains_key("campaign_mapping_ref") {
                "campaign_mapping_sha256"
            } else {
                "campaign_mapping_ref"
            },
        ));
    }
    if origin(string("public_origin")).unwrap().origin()
        == origin(string("op_public_origin")).unwrap().origin()
    {
        return Err(error(Code::StaticConstraint, "op_public_origin"));
    }
    // Syntax only: numeric/DNS authorities are not resolved and no listener opens.
    for name in ["ingress_bind", "health_bind", "op_bind"] {
        if authority(string(name), None).is_none() {
            return Err(error(Code::InvalidValue, name));
        }
    }
    let deployment_id = serde_json::from_value(values["deployment_id"].clone())
        .map_err(|_| error(Code::InvalidValue, "deployment_id"))?;
    let region_id = serde_json::from_value(values["region_id"].clone())
        .map_err(|_| error(Code::InvalidValue, "region_id"))?;
    Ok(StaticConfig {
        deployment_id,
        region_id,
        config_version: versions
            .remove("config_version")
            .expect("required typed version"),
        op_session_hash_key_version: versions
            .remove("op_session_hash_key_version")
            .expect("required typed version"),
        session_credential_hash_key_version: versions
            .remove("session_credential_hash_key_version")
            .expect("required typed version"),
        values,
        defaulted,
    })
}
