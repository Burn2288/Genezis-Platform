//! Closed schema and execution contracts; validation is never authorization.
use crate::postgres::unit_of_work::CommitStatus;
use genezis_contracts::PositiveInteger;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fmt, str::FromStr, sync::Arc};

pub(crate) const MAX_WIRE_BYTES: usize = 65_536;
const MAX_DEPTH: usize = 32;
pub(crate) const VALIDATOR_ID: &str = "dev09.closed-schema.v1";
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExecutionErrorKind {
    InvalidSchema,
    UnsupportedSchema,
    InvalidInput,
    InvalidOutput,
    BindingMismatch,
    PortUnavailable,
    PolicyDenied,
    TransactionFailed,
    DeadlineExceeded,
}
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct ExecutionError {
    kind: ExecutionErrorKind,
    commit: Option<CommitStatus>,
    transaction: Option<crate::postgres::unit_of_work::TransactionErrorKind>,
}
impl ExecutionError {
    pub(crate) fn new(kind: ExecutionErrorKind) -> Self {
        Self {
            kind,
            commit: None,
            transaction: None,
        }
    }
    pub(crate) fn kind(&self) -> ExecutionErrorKind {
        self.kind
    }
    pub(crate) fn commit_status(&self) -> Option<CommitStatus> {
        self.commit
    }
    pub(crate) fn transaction_kind(
        &self,
    ) -> Option<crate::postgres::unit_of_work::TransactionErrorKind> {
        self.transaction
    }
    pub(super) fn transaction_error(
        error: crate::postgres::unit_of_work::TransactionError,
    ) -> Self {
        Self {
            kind: ExecutionErrorKind::TransactionFailed,
            commit: Some(error.commit_status()),
            transaction: Some(error.kind()),
        }
    }
    pub(super) fn confirmed_output_failure() -> Self {
        Self {
            kind: ExecutionErrorKind::InvalidOutput,
            commit: Some(CommitStatus::Confirmed),
            transaction: None,
        }
    }
}
impl fmt::Debug for ExecutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExecutionError")
            .field("kind", &self.kind)
            .field("commit", &self.commit)
            .field("transaction", &self.transaction)
            .finish()
    }
}
impl fmt::Display for ExecutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "EXECUTION_DENIED:{:?}", self.kind)
    }
}
impl std::error::Error for ExecutionError {}
fn err(kind: ExecutionErrorKind) -> ExecutionError {
    ExecutionError::new(kind)
}

/// Numeric lexemes remain exact, including beyond binary64 and machine bounds.
#[derive(Clone)]
enum Json {
    Null,
    Bool(bool),
    String(String),
    Number(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}
struct RawObject(BTreeMap<String, Box<RawValue>>);
impl<'de> Deserialize<'de> for RawObject {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = RawObject;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("closed object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<RawObject, A::Error> {
                let mut m = BTreeMap::new();
                while let Some(k) = a.next_key::<String>()? {
                    if m.contains_key(&k) {
                        return Err(serde::de::Error::custom("duplicate member"));
                    }
                    m.insert(k, a.next_value::<Box<RawValue>>()?);
                }
                Ok(RawObject(m))
            }
        }
        d.deserialize_map(V)
    }
}
impl Json {
    fn parse(wire: &[u8]) -> Result<Self, ExecutionError> {
        if wire.len() > MAX_WIRE_BYTES {
            return Err(err(ExecutionErrorKind::InvalidInput));
        }
        let raw: Box<RawValue> =
            serde_json::from_slice(wire).map_err(|_| err(ExecutionErrorKind::InvalidInput))?;
        Self::raw(&raw, 0)
    }
    fn raw(raw: &RawValue, depth: usize) -> Result<Self, ExecutionError> {
        if depth > MAX_DEPTH {
            return Err(err(ExecutionErrorKind::InvalidInput));
        }
        let s = raw.get();
        let bad = || err(ExecutionErrorKind::InvalidInput);
        Ok(match s.as_bytes().first() {
            Some(b'{') => {
                let m: RawObject = serde_json::from_str(s).map_err(|_| bad())?;
                Json::Object(
                    m.0.into_iter()
                        .map(|(k, v)| Ok((k, Self::raw(&v, depth + 1)?)))
                        .collect::<Result<_, ExecutionError>>()?,
                )
            }
            Some(b'[') => {
                let a: Vec<Box<RawValue>> = serde_json::from_str(s).map_err(|_| bad())?;
                Json::Array(
                    a.iter()
                        .map(|v| Self::raw(v, depth + 1))
                        .collect::<Result<_, _>>()?,
                )
            }
            Some(b'"') => Json::String(serde_json::from_str(s).map_err(|_| bad())?),
            Some(b't') => Json::Bool(true),
            Some(b'f') => Json::Bool(false),
            Some(b'n') => Json::Null,
            Some(b'-' | b'0'..=b'9') => Json::Number(s.to_owned()),
            _ => return Err(bad()),
        })
    }
    fn object(&self) -> Option<&BTreeMap<String, Json>> {
        if let Self::Object(v) = self {
            Some(v)
        } else {
            None
        }
    }
    fn string(&self) -> Option<&str> {
        if let Self::String(v) = self {
            Some(v)
        } else {
            None
        }
    }
    fn integer(&self) -> Option<ExactInt> {
        if let Self::Number(v) = self {
            ExactInt::parse(v)
        } else {
            None
        }
    }
    fn equal(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::String(a), Self::String(b)) => a == b,
            (Self::Number(_), Self::Number(_)) => self
                .integer()
                .zip(other.integer())
                .is_some_and(|(a, b)| a == b),
            _ => false,
        }
    }
}
#[derive(Clone, Eq, PartialEq)]
struct ExactInt {
    negative: bool,
    magnitude: Option<PositiveInteger>,
}
impl ExactInt {
    fn parse(s: &str) -> Option<Self> {
        let negative = s.starts_with('-');
        let abs = s.strip_prefix('-').unwrap_or(s);
        let mantissa = abs.split(['e', 'E']).next()?;
        if mantissa.bytes().all(|c| c == b'0' || c == b'.') {
            return Some(Self {
                negative: false,
                magnitude: None,
            });
        }
        Some(Self {
            negative,
            magnitude: Some(PositiveInteger::from_str(abs).ok()?),
        })
    }
    fn as_i64(&self) -> Option<i64> {
        let Some(m) = &self.magnitude else {
            return Some(0);
        };
        let bound = PositiveInteger::from_str(if self.negative {
            "9223372036854775808"
        } else {
            "9223372036854775807"
        })
        .ok()?;
        if m > &bound {
            return None;
        }
        let text = m.to_string();
        let (digits, exponent) = text.split_once('e')?;
        let value = digits
            .parse::<i128>()
            .ok()?
            .checked_mul(10i128.checked_pow(exponent.parse().ok()?)?)?;
        i64::try_from(if self.negative { -value } else { value }).ok()
    }
}
impl Ord for ExactInt {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        match self.negative.cmp(&o.negative) {
            std::cmp::Ordering::Equal => {
                if self.negative {
                    o.magnitude.cmp(&self.magnitude)
                } else {
                    self.magnitude.cmp(&o.magnitude)
                }
            }
            std::cmp::Ordering::Less => std::cmp::Ordering::Greater,
            std::cmp::Ordering::Greater => std::cmp::Ordering::Less,
        }
    }
}
impl PartialOrd for ExactInt {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

/// Deliberately finite profile: no refs/combinators/formats or ignored constraints.
struct Schema {
    kind: String,
    properties: BTreeMap<String, Schema>,
    required: Vec<String>,
    minimum: Option<ExactInt>,
    maximum: Option<ExactInt>,
    min_length: Option<usize>,
    max_length: Option<usize>,
    literal: Option<Json>,
    values: Option<Vec<Json>>,
}
impl Schema {
    fn compile(node: &Json) -> Result<Self, ExecutionError> {
        let m = node
            .object()
            .ok_or_else(|| err(ExecutionErrorKind::InvalidSchema))?;
        for k in m.keys() {
            if ![
                "type",
                "properties",
                "required",
                "additionalProperties",
                "minimum",
                "maximum",
                "minLength",
                "maxLength",
                "const",
                "enum",
                "$schema",
                "$id",
                "title",
                "description",
                "$comment",
            ]
            .contains(&k.as_str())
            {
                return Err(err(ExecutionErrorKind::UnsupportedSchema));
            }
        }
        for name in ["$schema", "$id", "title", "description", "$comment"] {
            if let Some(v) = m.get(name) {
                if v.string().is_none() {
                    return Err(err(ExecutionErrorKind::InvalidSchema));
                }
            }
        }
        if m.get("$schema")
            .and_then(Json::string)
            .is_some_and(|v| v != "https://json-schema.org/draft/2020-12/schema")
        {
            return Err(err(ExecutionErrorKind::UnsupportedSchema));
        }
        let kind = m
            .get("type")
            .and_then(Json::string)
            .ok_or_else(|| err(ExecutionErrorKind::UnsupportedSchema))?
            .to_owned();
        if !["object", "string", "integer", "boolean", "null"].contains(&kind.as_str()) {
            return Err(err(ExecutionErrorKind::UnsupportedSchema));
        }
        let mut properties = BTreeMap::new();
        let mut required = Vec::new();
        if kind == "object" {
            if !matches!(m.get("additionalProperties"), Some(Json::Bool(false))) {
                return Err(err(ExecutionErrorKind::UnsupportedSchema));
            }
            if let Some(p) = m.get("properties") {
                for (k, v) in p
                    .object()
                    .ok_or_else(|| err(ExecutionErrorKind::InvalidSchema))?
                {
                    properties.insert(k.clone(), Self::compile(v)?);
                }
            }
            if let Some(v) = m.get("required") {
                let Json::Array(a) = v else {
                    return Err(err(ExecutionErrorKind::InvalidSchema));
                };
                for name in a {
                    let n = name
                        .string()
                        .ok_or_else(|| err(ExecutionErrorKind::InvalidSchema))?;
                    if required.iter().any(|r| r == n) || !properties.contains_key(n) {
                        return Err(err(ExecutionErrorKind::InvalidSchema));
                    }
                    required.push(n.to_owned());
                }
            }
        } else if ["properties", "required", "additionalProperties"]
            .iter()
            .any(|k| m.contains_key(*k))
        {
            return Err(err(ExecutionErrorKind::UnsupportedSchema));
        }
        if kind != "integer" && ["minimum", "maximum"].iter().any(|k| m.contains_key(*k)) {
            return Err(err(ExecutionErrorKind::UnsupportedSchema));
        }
        if kind != "string"
            && ["minLength", "maxLength"]
                .iter()
                .any(|k| m.contains_key(*k))
        {
            return Err(err(ExecutionErrorKind::UnsupportedSchema));
        }
        let integer = |k: &str| {
            m.get(k)
                .map(|v| {
                    v.integer()
                        .ok_or_else(|| err(ExecutionErrorKind::InvalidSchema))
                })
                .transpose()
        };
        let length = |k: &str| -> Result<Option<usize>, ExecutionError> {
            integer(k)?
                .map(|v| {
                    v.as_i64()
                        .and_then(|i| usize::try_from(i).ok())
                        .ok_or_else(|| err(ExecutionErrorKind::InvalidSchema))
                })
                .transpose()
        };
        let minimum = integer("minimum")?;
        let maximum = integer("maximum")?;
        let min_length = length("minLength")?;
        let max_length = length("maxLength")?;
        if minimum
            .as_ref()
            .zip(maximum.as_ref())
            .is_some_and(|(a, b)| a > b)
            || min_length.zip(max_length).is_some_and(|(a, b)| a > b)
        {
            return Err(err(ExecutionErrorKind::InvalidSchema));
        }
        let literal = m.get("const").cloned();
        let values = if let Some(Json::Array(a)) = m.get("enum") {
            if a.is_empty() {
                return Err(err(ExecutionErrorKind::InvalidSchema));
            }
            Some(a.clone())
        } else if m.contains_key("enum") {
            return Err(err(ExecutionErrorKind::InvalidSchema));
        } else {
            None
        };
        if let Some(values) = &values {
            for (index, value) in values.iter().enumerate() {
                if values[..index].iter().any(|prior| prior.equal(value)) {
                    return Err(err(ExecutionErrorKind::InvalidSchema));
                }
            }
        }
        let schema = Self {
            kind,
            properties,
            required,
            minimum,
            maximum,
            min_length,
            max_length,
            literal,
            values,
        };
        for v in schema.literal.iter().chain(schema.values.iter().flatten()) {
            if matches!(v, Json::Object(_) | Json::Array(_)) {
                return Err(err(ExecutionErrorKind::UnsupportedSchema));
            }
            if !schema.base_valid(v) {
                return Err(err(ExecutionErrorKind::InvalidSchema));
            }
        }
        Ok(schema)
    }
    fn base_valid(&self, v: &Json) -> bool {
        match (self.kind.as_str(), v) {
            ("object", Json::Object(m)) => {
                self.required.iter().all(|k| m.contains_key(k))
                    && m.iter()
                        .all(|(k, v)| self.properties.get(k).is_some_and(|s| s.valid(v)))
            }
            ("string", Json::String(v)) => {
                let n = v.chars().count();
                self.min_length.is_none_or(|a| n >= a) && self.max_length.is_none_or(|b| n <= b)
            }
            ("integer", Json::Number(_)) => v.integer().is_some_and(|n| {
                self.minimum.as_ref().is_none_or(|a| &n >= a)
                    && self.maximum.as_ref().is_none_or(|b| &n <= b)
            }),
            ("boolean", Json::Bool(_)) | ("null", Json::Null) => true,
            _ => false,
        }
    }
    fn valid(&self, v: &Json) -> bool {
        self.base_valid(v)
            && self.literal.as_ref().is_none_or(|l| l.equal(v))
            && self
                .values
                .as_ref()
                .is_none_or(|a| a.iter().any(|x| x.equal(v)))
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SchemaRole {
    Request,
    Result,
    Error,
}
#[derive(Clone)]
pub(crate) struct BoundSchema {
    child: &'static str,
    version: PositiveInteger,
    role: SchemaRole,
    reference: &'static str,
    source: &'static str,
    digest: [u8; 32],
    schema: Arc<Schema>,
}
impl BoundSchema {
    pub(crate) fn compiled(
        child: &'static str,
        version: PositiveInteger,
        role: SchemaRole,
        reference: &'static str,
        source: &'static str,
    ) -> Result<Self, ExecutionError> {
        if child.is_empty() || !reference.ends_with("#") {
            return Err(err(ExecutionErrorKind::InvalidSchema));
        }
        let json =
            Json::parse(source.as_bytes()).map_err(|_| err(ExecutionErrorKind::InvalidSchema))?;
        let schema = Arc::new(Schema::compile(&json)?);
        Ok(Self {
            child,
            version,
            role,
            reference,
            source,
            digest: Sha256::digest(source.as_bytes()).into(),
            schema,
        })
    }
    pub(crate) fn child(&self) -> &str {
        self.child
    }
    pub(crate) fn version(&self) -> &PositiveInteger {
        &self.version
    }
    pub(crate) fn role(&self) -> SchemaRole {
        self.role
    }
    pub(crate) fn reference(&self) -> &str {
        self.reference
    }
    pub(crate) fn digest(&self) -> [u8; 32] {
        self.digest
    }
    pub(crate) fn source(&self) -> &'static str {
        self.source
    }
    pub(crate) fn validator_id(&self) -> &'static str {
        VALIDATOR_ID
    }
    fn validate(&self, wire: &[u8]) -> Result<Json, ExecutionError> {
        let v = Json::parse(wire)?;
        if !self.schema.valid(&v) {
            return Err(err(ExecutionErrorKind::InvalidInput));
        }
        Ok(v)
    }
}
#[derive(Clone)]
pub(crate) struct SchemaBindings {
    request: BoundSchema,
    result: BoundSchema,
    error: BoundSchema,
}
impl SchemaBindings {
    pub(crate) fn new(
        request: BoundSchema,
        result: BoundSchema,
        error: BoundSchema,
    ) -> Result<Self, ExecutionError> {
        if request.role != SchemaRole::Request
            || result.role != SchemaRole::Result
            || error.role != SchemaRole::Error
            || request.child != result.child
            || request.child != error.child
            || request.version != result.version
            || request.version != error.version
        {
            return Err(err(ExecutionErrorKind::BindingMismatch));
        }
        Ok(Self {
            request,
            result,
            error,
        })
    }
    pub(crate) fn request(&self) -> &BoundSchema {
        &self.request
    }
    pub(crate) fn result(&self) -> &BoundSchema {
        &self.result
    }
    pub(crate) fn error(&self) -> &BoundSchema {
        &self.error
    }
}

const READ_REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"input":{"type":"object","properties":{"text":{"type":"string","maxLength":120}},"required":["text"],"additionalProperties":false}},"required":["request_id","scope_id","input"],"additionalProperties":false}"#;

const CREATE_REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"idempotency_key":{"type":"string","minLength":1,"maxLength":2048},"expected_version":{"type":"integer","minimum":1,"const":1},"input":{"type":"object","properties":{"value":{"type":"integer","minimum":-9223372036854775808,"maximum":9223372036854775807}},"required":["value"],"additionalProperties":false}},"required":["request_id","scope_id","idempotency_key","expected_version","input"],"additionalProperties":false}"#;

const UPDATE_REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"idempotency_key":{"type":"string","minLength":1,"maxLength":2048},"expected_version":{"type":"integer","minimum":1},"input":{"type":"object","properties":{"value":{"type":"integer","minimum":-9223372036854775808,"maximum":9223372036854775807},"target":{"type":"string","minLength":1,"maxLength":128}},"required":["value","target"],"additionalProperties":false}},"required":["request_id","scope_id","idempotency_key","expected_version","input"],"additionalProperties":false}"#;

const ECHO_RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"echo":{"type":"string","maxLength":120}},"required":["echo"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;

const EXTENSION_RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"length":{"type":"integer","minimum":0,"maximum":120}},"required":["length"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;

const MUTATION_RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"record_id":{"type":"string","minLength":1,"maxLength":128},"version":{"type":"integer","minimum":1},"replay":{"type":"boolean"}},"required":["receipt_id","record_id","version","replay"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;

const ERROR_SCHEMA: &str = r#"{"type":"object","properties":{"code":{"type":"string","enum":["InvalidSchema","UnsupportedSchema","InvalidInput","InvalidOutput","BindingMismatch","PortUnavailable","PolicyDenied","TransactionFailed","DeadlineExceeded"]},"commit_status":{"type":"string","enum":["NotAttempted","Rejected","NotConfirmed","Confirmed"]}},"required":["code"],"additionalProperties":false}"#;

use super::policy::PolicyBoundInvocation;
use super::registry::{ExecutionKind, SelectedCommand};

pub(crate) struct InputBinding(Arc<()>);
impl InputBinding {
    pub(crate) fn matches(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
#[derive(Clone)]
pub(crate) struct HandlerObserver(Arc<std::sync::atomic::AtomicU64>);
impl HandlerObserver {
    pub(crate) fn calls(&self) -> u64 {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}
pub(crate) struct ValidatedInput {
    selected: SelectedCommand,
    payload: Json,
    binding: InputBinding,
    observer: HandlerObserver,
}
impl ValidatedInput {
    pub(crate) fn selected(&self) -> &SelectedCommand {
        &self.selected
    }
    pub(crate) fn observer(&self) -> HandlerObserver {
        self.observer.clone()
    }
    fn entered_handler(&self) {
        self.observer
            .0
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
    pub(crate) fn binding(&self) -> InputBinding {
        InputBinding(Arc::clone(&self.binding.0))
    }
    pub(crate) fn requested_scope(&self) -> Option<&str> {
        self.field("scope_id").and_then(Json::string)
    }
    pub(crate) fn idempotency_key(&self) -> Result<&str, ExecutionError> {
        self.field("idempotency_key")
            .and_then(Json::string)
            .ok_or_else(|| err(ExecutionErrorKind::InvalidInput))
    }
    pub(crate) fn request_id(&self) -> &str {
        self.field("request_id")
            .and_then(Json::string)
            .unwrap_or("")
    }
    fn field(&self, name: &str) -> Option<&Json> {
        self.payload.object()?.get(name)
    }
    fn input(&self, name: &str) -> Option<&Json> {
        self.field("input")?.object()?.get(name)
    }
    fn text(&self) -> Result<&str, ExecutionError> {
        self.input("text")
            .and_then(Json::string)
            .ok_or_else(|| err(ExecutionErrorKind::InvalidInput))
    }
}
pub(crate) struct ScopedReadView<'a> {
    scope_id: &'a str,
    actor_id: &'a str,
}
impl ScopedReadView<'_> {
    pub(crate) fn scope_id(&self) -> &str {
        self.scope_id
    }
    pub(crate) fn actor_id(&self) -> &str {
        self.actor_id
    }
}
type ReadCallback = fn(&ValidatedInput, &ScopedReadView<'_>) -> Result<Vec<u8>, ExecutionError>;
#[derive(Clone, Copy)]
enum HandlerEntry {
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    Privacy,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    OpAuth,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    OpCase,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    OpCaseRead,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    Support,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    Automation,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    Rules,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    EffectOutbox,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    EventInbox,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    Byob,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    ByobIntake,
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    ProjectTeam,
    #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
    Mfa,
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    IdentityRefresh,
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    IdentityRevoke,
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    IdentityApplication,
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    IdentityBootstrap,
    Read(ReadCallback),
    Create,
    Update,
}
#[derive(Clone)]
pub(crate) struct HandlerBinding {
    id: &'static str,
    entry: HandlerEntry,
}
impl HandlerBinding {
    pub(crate) fn read(id: &'static str, callback: ReadCallback) -> Result<Self, ExecutionError> {
        if id.is_empty() || id.chars().count() > 128 {
            return Err(err(ExecutionErrorKind::BindingMismatch));
        }
        Ok(Self {
            id,
            entry: HandlerEntry::Read(callback),
        })
    }
    pub(crate) fn id(&self) -> &'static str {
        self.id
    }
    pub(crate) fn kind(&self) -> ExecutionKind {
        match self.entry {
            HandlerEntry::Read(_) => ExecutionKind::Read,
            _ => ExecutionKind::ProtectedMutation,
        }
    }
    pub(crate) fn port_ids(&self) -> &'static [&'static str] {
        match self.entry {
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::OpAuth|HandlerEntry::OpCase|HandlerEntry::OpCaseRead=>&["dev11.fixture.mfa.transaction.v1"],
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::EventInbox|HandlerEntry::EffectOutbox|HandlerEntry::Rules|HandlerEntry::Automation|HandlerEntry::Support|HandlerEntry::Privacy=>&["dev11.fixture.mfa.transaction.v1"],
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::Byob|HandlerEntry::ByobIntake=>&["dev11.fixture.mfa.transaction.v1"],
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::ProjectTeam => &["dev11.fixture.mfa.transaction.v1"],
            #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
            HandlerEntry::Mfa => &["dev11.fixture.mfa.transaction.v1"],
            HandlerEntry::Read(_) => &["dev09.fixture.read.v1"],
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            HandlerEntry::IdentityBootstrap
            | HandlerEntry::IdentityApplication
            | HandlerEntry::IdentityRevoke
            | HandlerEntry::IdentityRefresh => &["dev10.fixture.session.transaction.v1"],
            _ => &["dev08.fixture.transaction.v1"],
        }
    }
}
#[derive(Clone)]
pub(crate) struct ExecutionContract {
    schemas: SchemaBindings,
    handler: HandlerBinding,
}
impl ExecutionContract {
    pub(crate) fn new(
        schemas: SchemaBindings,
        handler: HandlerBinding,
    ) -> Result<Self, ExecutionError> {
        let c = Self { schemas, handler };
        c.validate_registration()?;
        Ok(c)
    }
    pub(crate) fn schemas(&self) -> &SchemaBindings {
        &self.schemas
    }
    pub(crate) fn module_owner(&self) -> &'static str {
        "MOD-06"
    }
    pub(crate) fn handler_id(&self) -> &'static str {
        self.handler.id()
    }
    pub(crate) fn port_ids(&self) -> &'static [&'static str] {
        self.handler.port_ids()
    }
    pub(crate) fn handler(&self) -> &HandlerBinding {
        &self.handler
    }
    pub(crate) fn kind(&self) -> ExecutionKind {
        self.handler.kind()
    }
    pub(crate) fn validate_registration(&self) -> Result<(), ExecutionError> {
        let child = self.schemas.request.child;
        let version = &self.schemas.request.version;
        let valid = match self.handler.entry {
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::Privacy=>child=="dev22.fixture.privacy.execute.v1"&&version==&PositiveInteger::from_str("1").expect("constant"),
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::OpAuth=>child=="dev21.fixture.op.auth.v1"&&version==&PositiveInteger::from_str("1").expect("constant"),
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::OpCase=>child=="dev21.fixture.op.case.v1"&&version==&PositiveInteger::from_str("1").expect("constant"),
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::OpCaseRead=>child=="dev21.fixture.op.case.read.v1"&&version==&PositiveInteger::from_str("1").expect("constant"),
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::Support=>child=="dev20.fixture.support.execute.v1"&&version==&PositiveInteger::from_str("1").expect("constant"),
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::Automation=>child=="dev19.fixture.automation.execute.v1"&&version==&PositiveInteger::from_str("1").expect("constant"),
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::Rules=>child=="dev18.fixture.rules.execute.v1"&&version==&PositiveInteger::from_str("1").expect("constant"),
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::EffectOutbox=>child=="dev17.fixture.effects.execute.v1"&&version==&PositiveInteger::from_str("1").expect("constant"),
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::EventInbox=>child=="dev16.fixture.events.execute.v1"&&version==&PositiveInteger::from_str("1").expect("constant"),
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::Byob=> child=="dev14.fixture.byob.execute.v1" &&version==&PositiveInteger::from_str("1").expect("constant"),
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::ByobIntake=> child=="dev14.fixture.byob.intake.v1" &&version==&PositiveInteger::from_str("1").expect("constant"),
            #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
            HandlerEntry::ProjectTeam => child=="dev13.fixture.project-team.execute.v1" && version==&PositiveInteger::from_str("1").expect("constant"),
            #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
            HandlerEntry::Mfa => matches!(child,"dev11.fixture.mfa.execute.v1"|"dev12.fixture.authority.execute.v1") && version == &PositiveInteger::from_str("1").expect("constant"),
            HandlerEntry::Read(_) => child.starts_with("dev09.fixture."),
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            HandlerEntry::IdentityRefresh => {
                child == "dev10.fixture.session.refresh.v1"
                    && version == &PositiveInteger::from_str("1").expect("constant")
            }
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            HandlerEntry::IdentityRevoke => {
                child == "dev10.fixture.session.revoke.v1"
                    && version == &PositiveInteger::from_str("1").expect("constant")
            }
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            HandlerEntry::IdentityApplication => {
                child == "dev10.fixture.session.establish.v1"
                    && version == &PositiveInteger::from_str("1").expect("constant")
            }
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            HandlerEntry::IdentityBootstrap => {
                child == "dev10.fixture.bootstrap.consume.v1"
                    && version == &PositiveInteger::from_str("1").expect("constant")
            }
            HandlerEntry::Create => {
                child == "dev08.fixture.create.v1"
                    && version == &PositiveInteger::from_str("1").expect("constant")
            }
            HandlerEntry::Update => {
                child == "dev08.fixture.update.v1"
                    && version == &PositiveInteger::from_str("1").expect("constant")
            }
        };
        if !valid {
            return Err(err(ExecutionErrorKind::BindingMismatch));
        }
        Ok(())
    }
    pub(crate) fn fingerprint_material(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for schema in [
            &self.schemas.request,
            &self.schemas.result,
            &self.schemas.error,
        ] {
            for field in [
                schema.child(),
                &schema.version().to_string(),
                schema.reference(),
                schema.validator_id(),
            ] {
                bytes.extend_from_slice(&(field.len() as u64).to_be_bytes());
                bytes.extend_from_slice(field.as_bytes());
            }
            bytes.extend_from_slice(&schema.digest());
            bytes.push(match schema.role {
                SchemaRole::Request => 0,
                SchemaRole::Result => 1,
                SchemaRole::Error => 2,
            });
        }
        bytes.extend_from_slice(&(self.handler.id.len() as u64).to_be_bytes());
        bytes.extend_from_slice(self.handler.id.as_bytes());
        bytes.push(match self.kind() {
            ExecutionKind::Read => 0,
            ExecutionKind::ProtectedMutation => 1,
        });
        bytes
    }
}

/// These callbacks have no connection/store/transport/permit input. Trusted code
/// registration is not client extension or an authorization callback.
fn echo(input: &ValidatedInput, view: &ScopedReadView<'_>) -> Result<Vec<u8>, ExecutionError> {
    serde_json::to_vec(&serde_json::json!({"request_id":input.request_id(),"scope_id":view.scope_id(),"result":{"echo":input.text()?}})).map_err(|_|err(ExecutionErrorKind::InvalidOutput))
}
fn extension(input: &ValidatedInput, view: &ScopedReadView<'_>) -> Result<Vec<u8>, ExecutionError> {
    serde_json::to_vec(&serde_json::json!({"request_id":input.request_id(),"scope_id":view.scope_id(),"result":{"length":input.text()?.chars().count()}})).map_err(|_|err(ExecutionErrorKind::InvalidOutput))
}
/// Static contract compilation only: never activation, admission or a context.
pub(crate) fn synthetic_contract(
    child: &'static str,
    version: PositiveInteger,
) -> Result<ExecutionContract, ExecutionError> {
    let (request, result, handler, refs) = match child {
        "dev09.fixture.echo.v1" => (
            READ_REQUEST,
            ECHO_RESULT,
            HandlerBinding::read("dev09.echo.read.v1", echo)?,
            [
                "dev09.fixture.echo.request#",
                "dev09.fixture.echo.result#",
                "dev09.fixture.echo.error#",
            ],
        ),
        "dev09.fixture.extension.v1" => (
            READ_REQUEST,
            EXTENSION_RESULT,
            HandlerBinding::read("dev09.extension.read.v1", extension)?,
            [
                "dev09.fixture.extension.request#",
                "dev09.fixture.extension.result#",
                "dev09.fixture.extension.error#",
            ],
        ),
        "dev08.fixture.create.v1" => (
            CREATE_REQUEST,
            MUTATION_RESULT,
            HandlerBinding {
                id: "dev08.create.bridge.v1",
                entry: HandlerEntry::Create,
            },
            [
                "dev08.fixture.create.request#",
                "dev08.fixture.create.result#",
                "dev08.fixture.create.error#",
            ],
        ),
        "dev08.fixture.update.v1" => (
            UPDATE_REQUEST,
            MUTATION_RESULT,
            HandlerBinding {
                id: "dev08.update.bridge.v1",
                entry: HandlerEntry::Update,
            },
            [
                "dev08.fixture.update.request#",
                "dev08.fixture.update.result#",
                "dev08.fixture.update.error#",
            ],
        ),
        _ => return Err(err(ExecutionErrorKind::BindingMismatch)),
    };
    ExecutionContract::new(
        SchemaBindings::new(
            BoundSchema::compiled(
                child,
                version.clone(),
                SchemaRole::Request,
                refs[0],
                request,
            )?,
            BoundSchema::compiled(child, version.clone(), SchemaRole::Result, refs[1], result)?,
            BoundSchema::compiled(child, version, SchemaRole::Error, refs[2], ERROR_SCHEMA)?,
        )?,
        handler,
    )
}

pub(crate) fn validate_input(
    selected: &SelectedCommand,
    wire: &[u8],
) -> Result<ValidatedInput, ExecutionError> {
    let payload = selected
        .descriptor()
        .execution()
        .schemas
        .request
        .validate(wire)?;
    // NUL is representable JSON but not a PostgreSQL text selector/key.
    let object = payload
        .object()
        .ok_or_else(|| err(ExecutionErrorKind::InvalidInput))?;
    for key in ["request_id", "scope_id", "idempotency_key"] {
        if object
            .get(key)
            .and_then(Json::string)
            .is_some_and(|s| s.contains('\0'))
        {
            return Err(err(ExecutionErrorKind::InvalidInput));
        }
    }
    if object
        .get("input")
        .and_then(Json::object)
        .and_then(|m| m.get("target"))
        .and_then(Json::string)
        .is_some_and(|s| s.contains('\0'))
    {
        return Err(err(ExecutionErrorKind::InvalidInput));
    }
    Ok(ValidatedInput {
        selected: selected.clone(),
        payload,
        binding: InputBinding(Arc::new(())),
        observer: HandlerObserver(Arc::new(std::sync::atomic::AtomicU64::new(0))),
    })
}
pub(crate) struct CheckedOutput {
    selected: SelectedCommand,
    input: InputBinding,
    wire: Vec<u8>,
    commit: Option<CommitStatus>,
}
impl CheckedOutput {
    pub(crate) fn selected(&self) -> &SelectedCommand {
        &self.selected
    }
    pub(crate) fn matches_input(&self, input: &ValidatedInput) -> bool {
        self.input.matches(&input.binding) && self.selected.same_registration(input.selected())
    }
    pub(crate) fn wire(&self) -> &[u8] {
        &self.wire
    }
    pub(crate) fn commit_status(&self) -> Option<CommitStatus> {
        self.commit
    }
    pub(crate) fn commit_knowledge(&self) -> CommitStatus {
        self.commit.unwrap_or(CommitStatus::NotAttempted)
    }
    pub(crate) fn into_wire(self) -> Vec<u8> {
        self.wire
    }
}
pub(crate) enum ExecutionPorts<'operation> {
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    Privacy(Box<super::privacy::PrivacyPorts>),
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    OpAuth(Box<super::op_case::OpAuthPorts>),
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    OpCase(Box<super::op_case::OpCasePorts>),
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    OpCaseRead(Box<super::op_case::OpCaseReadPorts>),
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    Support(Box<super::support::SupportPorts>),
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    Automation(Box<super::automation::AutomationPorts>),
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    Rules(Box<super::rules::RulesPorts>),
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    EffectOutbox(Box<super::effect_outbox::EffectOutboxPorts>),
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    EventInbox(Box<super::event_inbox::EventInboxPorts>),
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    Byob(Box<super::byob::ByobPorts>),
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    ByobIntake(Box<super::byob::PrivateIntakePorts>),
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    ProjectTeam(Box<super::project_team::ProjectTeamPorts<'operation>>),
    #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
    Mfa(Box<super::mfa::MfaPorts>),
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    IdentityRefresh(Box<super::identity_session::RefreshPorts<'operation>>),
    ReadOnly(std::marker::PhantomData<&'operation ()>),
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    IdentityRevoke(Box<super::identity_session::RevokePorts<'operation>>),
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    IdentityApplication(Box<super::identity_session::ApplicationPorts>),
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    IdentityBootstrap(Box<super::identity_session::BootstrapPorts>),
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    FixtureMutation {
        connection: crate::postgres::PostgresConnection,
        fault: crate::postgres::unit_of_work::isolated::FixtureFault,
    },
}

impl ExecutionPorts<'_> {
    pub(crate) fn read_only() -> Self {
        Self::ReadOnly(std::marker::PhantomData)
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn protected(
        connection: crate::postgres::PostgresConnection,
        fault: crate::postgres::unit_of_work::isolated::FixtureFault,
    ) -> Self {
        Self::FixtureMutation { connection, fault }
    }
}

/// Only sealed policy admission reaches the fixed compiled handler binding.
pub(crate) async fn execute(
    invocation: PolicyBoundInvocation,
    input: ValidatedInput,
    ports: ExecutionPorts<'_>,
    deadline: tokio::time::Instant,
) -> Result<CheckedOutput, ExecutionError> {
    let selected = input.selected().clone();
    match execute_inner(invocation, input, ports, deadline).await {
        Ok(output) => Ok(output),
        Err(error) => {
            // Fixed adapter errors still retain commit knowledge when a bound
            // error schema cannot represent the closed execution failure.
            if validate_error(&selected, &error).is_err() {
                return Err(ExecutionError {
                    kind: ExecutionErrorKind::InvalidOutput,
                    commit: error.commit,
                    transaction: error.transaction,
                });
            }
            Err(error)
        }
    }
}

async fn execute_inner(
    invocation: PolicyBoundInvocation,
    input: ValidatedInput,
    ports: ExecutionPorts<'_>,
    deadline: tokio::time::Instant,
) -> Result<CheckedOutput, ExecutionError> {
    invocation
        .revalidate(&input)
        .map_err(|_| err(ExecutionErrorKind::PolicyDenied))?;
    if tokio::time::Instant::now() >= deadline {
        return Err(err(ExecutionErrorKind::DeadlineExceeded));
    }
    let contract = input.selected.descriptor().execution();
    contract.validate_registration()?;
    let (wire, commit) = match contract.handler.entry {
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        HandlerEntry::Privacy=>{
            let ExecutionPorts::Privacy(p)=ports else{return Err(err(ExecutionErrorKind::PortUnavailable));};
            let argument=input.field("argument").and_then(Json::string).ok_or_else(||err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();super::privacy::execute(*p,input.request_id(),argument).await?
        },
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        HandlerEntry::OpAuth=>{
            let ExecutionPorts::OpAuth(p)=ports else{return Err(err(ExecutionErrorKind::PortUnavailable));};
            let argument=input.field("argument").and_then(Json::string).ok_or_else(||err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();super::op_case::execute_auth(*p,input.request_id(),argument).await?
        },
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        HandlerEntry::OpCase=>{
            let ExecutionPorts::OpCase(p)=ports else{return Err(err(ExecutionErrorKind::PortUnavailable));};
            let argument=input.field("argument").and_then(Json::string).ok_or_else(||err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();super::op_case::execute_case(*p,input.request_id(),argument).await?
        },
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        HandlerEntry::OpCaseRead=>{
            let ExecutionPorts::OpCaseRead(p)=ports else{return Err(err(ExecutionErrorKind::PortUnavailable));};
            let argument=input.field("argument").and_then(Json::string).ok_or_else(||err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();super::op_case::execute_read(*p,input.request_id(),argument).await?
        },
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        HandlerEntry::Support=>{
            let ExecutionPorts::Support(p)=ports else{return Err(err(ExecutionErrorKind::PortUnavailable));};
            let argument=input.field("argument").and_then(Json::string).ok_or_else(||err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();super::support::execute(*p,input.request_id(),argument).await?
        },
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        HandlerEntry::Automation=>{
            let ExecutionPorts::Automation(p)=ports else{return Err(err(ExecutionErrorKind::PortUnavailable));};
            let argument=input.field("argument").and_then(Json::string).ok_or_else(||err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();super::automation::execute(*p,input.request_id(),argument).await?
        },
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        HandlerEntry::Rules=>{
            let ExecutionPorts::Rules(p)=ports else{return Err(err(ExecutionErrorKind::PortUnavailable));};
            let argument=input.field("argument").and_then(Json::string).ok_or_else(||err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();super::rules::execute(*p,input.request_id(),argument).await?
        },
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        HandlerEntry::EffectOutbox=>{
            let ExecutionPorts::EffectOutbox(p)=ports else{return Err(err(ExecutionErrorKind::PortUnavailable));};
            let argument=input.field("argument").and_then(Json::string).ok_or_else(||err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();super::effect_outbox::execute(*p,input.request_id(),argument).await?
        },
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        HandlerEntry::EventInbox=>{
            let ExecutionPorts::EventInbox(p)=ports else{return Err(err(ExecutionErrorKind::PortUnavailable));};
            let argument=input.field("argument").and_then(Json::string).ok_or_else(||err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();super::event_inbox::execute(*p,input.request_id(),argument).await?
        },
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        HandlerEntry::Byob|HandlerEntry::ByobIntake=>{
            let argument=input.field("argument").and_then(Json::string).ok_or_else(||err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();
            match (contract.handler.entry,ports){
                (HandlerEntry::Byob,ExecutionPorts::Byob(p))=>super::byob::execute(*p,input.request_id(),argument).await?,
                (HandlerEntry::ByobIntake,ExecutionPorts::ByobIntake(p))=>super::byob::execute_private(*p,input.request_id(),argument).await?,
                _=>return Err(err(ExecutionErrorKind::PortUnavailable)),
            }
        },
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        HandlerEntry::ProjectTeam => {
            let ExecutionPorts::ProjectTeam(ports)=ports else{return Err(err(ExecutionErrorKind::PortUnavailable));};
            let argument=input.field("argument").and_then(Json::string).ok_or_else(||err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();super::project_team::execute(*ports,input.request_id(),argument,deadline).await?
        },
        #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
        HandlerEntry::Mfa => {
            let ExecutionPorts::Mfa(ports) = ports else { return Err(err(ExecutionErrorKind::PortUnavailable)); };
            let argument = input.field("argument").and_then(Json::string).ok_or_else(||err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();
            super::mfa::execute(*ports,input.request_id(),argument,deadline).await?
        },
        #[cfg(all(
            feature = "dev07-isolated-harness",
            debug_assertions,
            target_os = "linux"
        ))]
        HandlerEntry::IdentityRefresh => {
            let ExecutionPorts::IdentityRefresh(ports) = ports else {
                return Err(err(ExecutionErrorKind::PortUnavailable));
            };
            input.entered_handler();
            super::identity_session::execute_refresh(*ports, input.request_id(), deadline).await?
        }
        #[cfg(all(
            feature = "dev07-isolated-harness",
            debug_assertions,
            target_os = "linux"
        ))]
        HandlerEntry::IdentityRevoke => {
            let ExecutionPorts::IdentityRevoke(ports) = ports else {
                return Err(err(ExecutionErrorKind::PortUnavailable));
            };
            input.entered_handler();
            super::identity_session::execute_revoke(*ports, input.request_id(), deadline).await?
        }
        #[cfg(all(
            feature = "dev07-isolated-harness",
            debug_assertions,
            target_os = "linux"
        ))]
        HandlerEntry::IdentityApplication => {
            let ExecutionPorts::IdentityApplication(ports) = ports else {
                return Err(err(ExecutionErrorKind::PortUnavailable));
            };
            let key = input
                .field("idempotency_key")
                .and_then(Json::string)
                .ok_or_else(|| err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();
            super::identity_session::execute_application(*ports, input.request_id(), key, deadline)
                .await?
        }
        #[cfg(all(
            feature = "dev07-isolated-harness",
            debug_assertions,
            target_os = "linux"
        ))]
        HandlerEntry::IdentityBootstrap => {
            let ExecutionPorts::IdentityBootstrap(ports) = ports else {
                return Err(err(ExecutionErrorKind::PortUnavailable));
            };
            let key = input
                .field("idempotency_key")
                .and_then(Json::string)
                .ok_or_else(|| err(ExecutionErrorKind::InvalidInput))?;
            input.entered_handler();
            super::identity_session::execute_bootstrap(*ports, input.request_id(), key, deadline)
                .await?
        }
        HandlerEntry::Read(callback) => {
            if !matches!(ports, ExecutionPorts::ReadOnly(_)) {
                return Err(err(ExecutionErrorKind::PortUnavailable));
            }
            let context = invocation.context();
            let view = ScopedReadView {
                scope_id: context.scope_id(),
                actor_id: context
                    .actor_id()
                    .ok_or_else(|| err(ExecutionErrorKind::PolicyDenied))?,
            };
            input.entered_handler();
            (callback(&input, &view)?, None)
        }
        HandlerEntry::Create | HandlerEntry::Update => {
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            {
                bridge(&invocation, &input, ports, deadline).await?
            }
            #[cfg(not(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            )))]
            {
                let _ = ports;
                return Err(err(ExecutionErrorKind::PortUnavailable));
            }
        }
    };
    let output = contract.schemas.result.validate(&wire).map_err(|_| {
        if commit == Some(CommitStatus::Confirmed) {
            ExecutionError::confirmed_output_failure()
        } else {
            err(ExecutionErrorKind::InvalidOutput)
        }
    })?;
    // Fixed envelope equality is separate from schema shape checks.
    let output = output
        .object()
        .ok_or_else(|| err(ExecutionErrorKind::InvalidOutput))?;
    if output.get("request_id").and_then(Json::string) != Some(input.request_id())
        || output.get("scope_id").and_then(Json::string) != Some(invocation.context().scope_id())
    {
        return Err(if commit == Some(CommitStatus::Confirmed) {
            ExecutionError::confirmed_output_failure()
        } else {
            err(ExecutionErrorKind::BindingMismatch)
        });
    }
    invocation.revalidate(&input).map_err(|_| ExecutionError {
        kind: ExecutionErrorKind::PolicyDenied,
        commit,
        transaction: None,
    })?;
    if tokio::time::Instant::now() >= deadline {
        return Err(ExecutionError {
            kind: ExecutionErrorKind::DeadlineExceeded,
            commit,
            transaction: None,
        });
    }
    Ok(CheckedOutput {
        selected: input.selected.clone(),
        input: input.binding(),
        wire,
        commit,
    })
}
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
async fn bridge(
    invocation: &PolicyBoundInvocation,
    input: &ValidatedInput,
    ports: ExecutionPorts<'_>,
    deadline: tokio::time::Instant,
) -> Result<(Vec<u8>, Option<CommitStatus>), ExecutionError> {
    use crate::postgres::unit_of_work::isolated::{
        FixtureTransactionRequest, FixtureTransactionResult, execute_fixture,
    };
    let ExecutionPorts::FixtureMutation { connection, fault } = ports else {
        return Err(err(ExecutionErrorKind::PortUnavailable));
    };
    let (scope, actor) = invocation
        .context()
        .fixture_scope_actor()
        .ok_or_else(|| err(ExecutionErrorKind::PolicyDenied))?;
    let key = input
        .field("idempotency_key")
        .and_then(Json::string)
        .ok_or_else(|| err(ExecutionErrorKind::InvalidInput))?
        .to_owned();
    let value = input
        .input("value")
        .and_then(Json::integer)
        .and_then(|v| v.as_i64())
        .ok_or_else(|| err(ExecutionErrorKind::InvalidInput))?;
    let expected = input
        .field("expected_version")
        .and_then(Json::integer)
        .and_then(|v| v.magnitude)
        .ok_or_else(|| err(ExecutionErrorKind::InvalidInput))?;
    let request = match input.selected.descriptor().execution().handler.entry {
        HandlerEntry::Create => FixtureTransactionRequest::create(scope, actor, key, value),
        HandlerEntry::Update => {
            let target = input
                .input("target")
                .and_then(Json::string)
                .ok_or_else(|| err(ExecutionErrorKind::InvalidInput))?;
            FixtureTransactionRequest::update(
                scope,
                actor,
                key,
                target.to_owned(),
                expected.to_string(),
                value,
            )
        }
        _ => return Err(err(ExecutionErrorKind::BindingMismatch)),
    }
    .map_err(ExecutionError::transaction_error)?;
    input.entered_handler();
    let outcome = execute_fixture(connection, request.with_fault(fault), deadline)
        .await
        .map_err(ExecutionError::transaction_error)?;
    match outcome {
        FixtureTransactionResult::Committed(v) => {
            let wire=serde_json::to_vec(&serde_json::json!({"request_id":input.request_id(),"scope_id":invocation.context().scope_id(),"result":{"receipt_id":v.receipt_id(),"record_id":v.aggregate_id(),"version":v.aggregate_version(),"replay":v.is_replay()}})).map_err(|_|ExecutionError::confirmed_output_failure())?;
            Ok((wire, Some(CommitStatus::Confirmed)))
        }
        _ => Err(err(ExecutionErrorKind::TransactionFailed)),
    }
}

pub(crate) fn validate_error(
    selected: &SelectedCommand,
    error: &ExecutionError,
) -> Result<Vec<u8>, ExecutionError> {
    let mut value = serde_json::json!({"code":format!("{:?}",error.kind)});
    if let Some(commit) = error.commit {
        value["commit_status"] = serde_json::Value::String(format!("{commit:?}"));
    }
    let wire = serde_json::to_vec(&value).map_err(|_| err(ExecutionErrorKind::InvalidOutput))?;
    selected
        .descriptor()
        .execution()
        .schemas
        .error
        .validate(&wire)
        .map_err(|_| err(ExecutionErrorKind::InvalidOutput))?;
    Ok(wire)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn compile(source: &'static str) -> Result<BoundSchema, ExecutionError> {
        BoundSchema::compiled(
            "dev09.fixture.echo.v1",
            "1".parse().unwrap(),
            SchemaRole::Request,
            "dev09.fixture.test.request#",
            source,
        )
    }
    #[test]
    fn duplicate_members_are_rejected_after_escape_decoding_at_every_depth() {
        for wire in [
            r#"{"a":1,"a":2}"#,
            r#"{"a":{"x":1,"\u0078":2}}"#,
            r#"[{"a":1,"a":2}]"#,
        ] {
            assert!(Json::parse(wire.as_bytes()).is_err());
        }
    }
    #[test]
    fn parser_rejects_trailing_data_invalid_unicode_and_excess_depth() {
        for wire in [r#"{} {}"#, r#""\ud800""#, r#"{"\udfff":0}"#, r#"[01]"#] {
            assert!(Json::parse(wire.as_bytes()).is_err());
        }
        let deep = "[".repeat(MAX_DEPTH + 2) + "0" + &"]".repeat(MAX_DEPTH + 2);
        assert!(Json::parse(deep.as_bytes()).is_err());
        assert!(Json::parse(&vec![b' '; MAX_WIRE_BYTES + 1]).is_err());
    }
    #[test]
    fn exact_numeric_equality_and_order_do_not_round_above_binary64() {
        let a = ExactInt::parse("9007199254740992").unwrap();
        let b = ExactInt::parse("9007199254740993").unwrap();
        assert!(a < b);
        assert!(ExactInt::parse("1") == ExactInt::parse("1.00e0"));
        assert!(ExactInt::parse("1.1").is_none());
        assert!(ExactInt::parse("-2").unwrap() < ExactInt::parse("-1").unwrap());
        assert!(ExactInt::parse("-0e500") == ExactInt::parse("0"));
        assert_eq!(
            ExactInt::parse("-9223372036854775808").unwrap().as_i64(),
            Some(i64::MIN)
        );
        assert_eq!(
            ExactInt::parse("9223372036854775807").unwrap().as_i64(),
            Some(i64::MAX)
        );
        assert_eq!(
            ExactInt::parse("9223372036854775808").unwrap().as_i64(),
            None
        );
        assert_eq!(ExactInt::parse("1e99999").unwrap().as_i64(), None);
    }
    #[test]
    fn every_unimplemented_schema_constraint_is_rejected_at_compile_time() {
        for source in [
            r#"{"type":"integer","multipleOf":2}"#,
            r#"{"type":"string","format":"date-time"}"#,
            r#"{"type":"string","pattern":"x"}"#,
            r#"{"type":"integer","allOf":[]}"#,
            r#"{"type":"array","items":{"type":"integer"}}"#,
            r#"{"type":"integer","$ref":"remote#"}"#,
            r#"{"type":["integer","null"]}"#,
        ] {
            assert_eq!(
                compile(source).err().unwrap().kind(),
                ExecutionErrorKind::UnsupportedSchema
            );
        }
        assert!(
            compile(r#"{"type":"object","properties":{},"additionalProperties":true}"#).is_err()
        );
    }
    #[test]
    fn required_optional_null_and_unknown_fields_are_distinct() {
        let schema=compile(r#"{"type":"object","properties":{"required":{"type":"string"},"optional":{"type":"null"}},"required":["required"],"additionalProperties":false}"#).unwrap();
        assert!(schema.validate(br#"{"required":"x"}"#).is_ok());
        assert!(
            schema
                .validate(br#"{"required":"x","optional":null}"#)
                .is_ok()
        );
        for wire in [
            br#"{}"#.as_slice(),
            br#"{"required":null}"#,
            br#"{"required":"x","extra":0}"#,
            br#"{"required":"x","optional":"null"}"#,
        ] {
            assert!(schema.validate(wire).is_err());
        }
    }
    #[test]
    fn unicode_bounds_count_scalars_not_utf8_bytes() {
        let schema = compile(r#"{"type":"string","minLength":1,"maxLength":2}"#).unwrap();
        assert!(schema.validate("\"я🙂\"".as_bytes()).is_ok());
        assert!(schema.validate("\"я🙂я\"".as_bytes()).is_err());
        assert!(schema.validate(br#""""#).is_err());
    }
    #[test]
    fn exact_integer_schema_bounds_and_const_are_all_enforced() {
        let schema=compile(r#"{"type":"integer","minimum":9007199254740993,"maximum":9007199254740993,"const":9007199254740993}"#).unwrap();
        assert!(schema.validate(b"9007199254740993").is_ok());
        assert!(schema.validate(b"9007199254740992").is_err());
        assert!(schema.validate(b"9007199254740994").is_err());
        let schema = compile(r#"{"type":"integer","enum":[1,2]}"#).unwrap();
        assert!(schema.validate(b"1e0").is_ok());
        assert!(schema.validate(b"3").is_err());
    }
    #[test]
    fn malformed_schema_and_unsupported_literal_objects_fail_closed() {
        for source in [
            r#"{"type":"string","minimum":1}"#,
            r#"{"type":"string","minLength":-1}"#,
            r#"{"type":"integer","minimum":2,"maximum":1}"#,
            r#"{"type":"boolean","enum":[]}"#,
            r#"{"type":"object","properties":{},"required":["missing"],"additionalProperties":false}"#,
        ] {
            assert!(compile(source).is_err());
        }
        assert_eq!(
            compile(r#"{"type":"object","properties":{},"additionalProperties":false,"const":{}}"#)
                .err()
                .unwrap()
                .kind(),
            ExecutionErrorKind::UnsupportedSchema
        );
    }
    #[test]
    fn schema_identity_roles_and_exact_bytes_are_retained() {
        let a = compile(r#"{"type":"integer"}"#).unwrap();
        let b = compile(r#"{ "type":"integer" }"#).unwrap();
        assert_ne!(a.digest(), b.digest());
        assert_eq!(a.source(), r#"{"type":"integer"}"#);
        assert_eq!(a.validator_id(), VALIDATOR_ID);
        assert!(SchemaBindings::new(a.clone(), a.clone(), a).is_err());
    }
    #[test]
    fn only_actual_fixed_backend_children_can_use_mutation_handler() {
        assert!(synthetic_contract("dev08.fixture.create.v1", "1".parse().unwrap()).is_ok());
        assert!(synthetic_contract("dev08.fixture.update.v1", "1".parse().unwrap()).is_ok());
        assert!(synthetic_contract("dev08.fixture.create.v1", "2".parse().unwrap()).is_err());
        assert!(
            synthetic_contract("dev09.fixture.mutation.alias.v1", "1".parse().unwrap()).is_err()
        );
        assert!(synthetic_contract("CR-01.project.create.v1", "1".parse().unwrap()).is_err());
    }
    #[test]
    fn compiled_extension_has_distinct_read_handler_and_result_schema() {
        let echo = synthetic_contract("dev09.fixture.echo.v1", "1".parse().unwrap()).unwrap();
        let extra = synthetic_contract("dev09.fixture.extension.v1", "1".parse().unwrap()).unwrap();
        assert_ne!(echo.handler().id(), extra.handler().id());
        assert_ne!(
            echo.schemas().result().digest(),
            extra.schemas().result().digest()
        );
        assert_ne!(echo.fingerprint_material(), extra.fingerprint_material());
        assert_eq!(echo.handler().port_ids(), &["dev09.fixture.read.v1"]);
    }
    #[test]
    fn output_failure_after_commit_retains_confirmed_knowledge_without_payload() {
        let e = ExecutionError::confirmed_output_failure();
        assert_eq!(e.commit_status(), Some(CommitStatus::Confirmed));
        assert_eq!(e.kind(), ExecutionErrorKind::InvalidOutput);
        assert_eq!(e.to_string(), "EXECUTION_DENIED:InvalidOutput");
        assert!(!format!("{e:?}").contains("secret-marker"));
    }
}

/// Trusted static module composition, not an active synthetic policy source.
/// Boolean options select a finite fixture set; neither grants authorization.
pub(crate) fn fixture_registrations(
    include_extension: bool,
    include_mutations: bool,
) -> Result<Vec<super::registry::TrustedModuleRegistration>, ExecutionError> {
    use super::policy::PolicySpec;
    use super::registry::{
        CommandDescriptor, CommandId, CommandKey, ContractManifest, ContractVersion, DispatchLane,
        TrustedModuleRegistration,
    };
    let mut children = vec!["dev09.fixture.echo.v1"];
    if include_extension {
        children.push("dev09.fixture.extension.v1");
    }
    if include_mutations {
        children.extend(["dev08.fixture.create.v1", "dev08.fixture.update.v1"]);
    }
    children
        .into_iter()
        .map(|child| {
            let execution = synthetic_contract(child, "1".parse().expect("constant"))?;
            let kind = execution.kind();
            let policy = match kind {
                ExecutionKind::Read => PolicySpec::fixture_read(),
                ExecutionKind::ProtectedMutation => PolicySpec::fixture_mutation(),
            };
            let key = CommandKey::new(
                ContractManifest::V2,
                CommandId::parse_selector(child.to_owned())
                    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
                ContractVersion::parse_selector("1")
                    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
            );
            let descriptor = CommandDescriptor::new(
                key,
                "MOD-06",
                DispatchLane::Normal,
                kind,
                policy,
                execution,
            )
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
            TrustedModuleRegistration::new(descriptor)
                .map_err(|_| err(ExecutionErrorKind::BindingMismatch))
        })
        .collect()
}

#[cfg(all(
    test,
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
mod execution_tests {
    use super::super::{
        policy::{
            self,
            isolated::{FixturePolicyChange, FixturePolicyScenario, FixturePolicySource},
        },
        registry::{CommandId, CommandKey, ContractManifest, ContractVersion, RegistryCandidate},
    };
    use super::*;
    fn selected(child: &str) -> SelectedCommand {
        let snapshot = Arc::new(
            RegistryCandidate::build(fixture_registrations(true, true).unwrap())
                .unwrap()
                .into_snapshot("1".parse().unwrap()),
        );
        snapshot
            .lookup(&CommandKey::new(
                ContractManifest::V2,
                CommandId::parse_selector(child.to_owned()).unwrap(),
                ContractVersion::parse_selector("1").unwrap(),
            ))
            .unwrap()
    }
    fn read_input(selected: &SelectedCommand, scope: &str) -> ValidatedInput {
        validate_input(
            selected,
            &serde_json::to_vec(
                &serde_json::json!({"request_id":"r","scope_id":scope,"input":{"text":"я🙂"}}),
            )
            .unwrap(),
        )
        .unwrap()
    }
    fn deadline() -> tokio::time::Instant {
        tokio::time::Instant::now() + std::time::Duration::from_secs(5)
    }
    #[tokio::test]
    async fn actual_echo_and_independent_extension_return_scoped_distinct_output() {
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        for (child, expected) in [
            ("dev09.fixture.echo.v1", serde_json::json!({"echo":"я🙂"})),
            (
                "dev09.fixture.extension.v1",
                serde_json::json!({"length":2}),
            ),
        ] {
            let selection = selected(child);
            let input = read_input(&selection, "fixture-tenant-a");
            let observer = input.observer();
            assert_eq!(observer.calls(), 0);
            let invocation = policy::admit(&selection, &input, source.source()).unwrap();
            let output = execute(invocation, input, ExecutionPorts::read_only(), deadline())
                .await
                .unwrap();
            assert_eq!(observer.calls(), 1);
            assert!(output.selected().same_registration(&selection));
            let value: serde_json::Value = serde_json::from_slice(output.wire()).unwrap();
            assert_eq!(value["result"], expected);
            assert_eq!(value["scope_id"], "fixture-tenant-a");
            assert_eq!(output.commit_knowledge(), CommitStatus::NotAttempted);
        }
    }
    #[tokio::test]
    async fn revoke_after_admission_prevents_actual_callback_entry() {
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        let selected = selected("dev09.fixture.echo.v1");
        let input = read_input(&selected, "fixture-tenant-a");
        let observer = input.observer();
        let invocation = policy::admit(&selected, &input, source.source()).unwrap();
        source.transition(FixturePolicyChange::Revoke).unwrap();
        let error = execute(invocation, input, ExecutionPorts::read_only(), deadline())
            .await
            .err()
            .unwrap();
        assert_eq!(error.kind(), ExecutionErrorKind::PolicyDenied);
        assert_eq!(observer.calls(), 0);
    }
    #[tokio::test]
    async fn equal_wire_is_not_same_admitted_input_identity() {
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        let selected = selected("dev09.fixture.echo.v1");
        let admitted = read_input(&selected, "fixture-tenant-a");
        let foreign = read_input(&selected, "fixture-tenant-a");
        let observer = foreign.observer();
        assert!(!admitted.binding().matches(&foreign.binding()));
        let invocation = policy::admit(&selected, &admitted, source.source()).unwrap();
        assert_eq!(
            execute(invocation, foreign, ExecutionPorts::read_only(), deadline())
                .await
                .err()
                .unwrap()
                .kind(),
            ExecutionErrorKind::PolicyDenied
        );
        assert_eq!(observer.calls(), 0);
    }
    #[tokio::test]
    async fn mutation_without_owned_connection_fails_before_backend_entry() {
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        let selected = selected("dev08.fixture.create.v1");
        let input=validate_input(&selected,br#"{"request_id":"r","scope_id":"fixture-tenant-a","idempotency_key":"k","expected_version":1,"input":{"value":7}}"#).unwrap();
        let observer = input.observer();
        let invocation = policy::admit(&selected, &input, source.source()).unwrap();
        assert_eq!(
            execute(invocation, input, ExecutionPorts::read_only(), deadline())
                .await
                .err()
                .unwrap()
                .kind(),
            ExecutionErrorKind::PortUnavailable
        );
        assert_eq!(observer.calls(), 0);
    }
    #[tokio::test]
    async fn expired_execution_deadline_does_not_invoke_handler() {
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        let selected = selected("dev09.fixture.echo.v1");
        let input = read_input(&selected, "fixture-tenant-a");
        let observer = input.observer();
        let invocation = policy::admit(&selected, &input, source.source()).unwrap();
        assert_eq!(
            execute(
                invocation,
                input,
                ExecutionPorts::read_only(),
                tokio::time::Instant::now()
            )
            .await
            .err()
            .unwrap()
            .kind(),
            ExecutionErrorKind::DeadlineExceeded
        );
        assert_eq!(observer.calls(), 0);
    }
    #[test]
    fn exact_selected_error_schema_preserves_commit_uncertainty_without_payload() {
        let selected = selected("dev08.fixture.create.v1");
        let error = ExecutionError {
            kind: ExecutionErrorKind::TransactionFailed,
            commit: Some(CommitStatus::NotConfirmed),
            transaction: Some(
                crate::postgres::unit_of_work::TransactionErrorKind::CommitNotConfirmed,
            ),
        };
        let wire = validate_error(&selected, &error).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&wire).unwrap();
        assert_eq!(
            value,
            serde_json::json!({"code":"TransactionFailed","commit_status":"NotConfirmed"})
        );
        assert_eq!(
            error.transaction_kind(),
            Some(crate::postgres::unit_of_work::TransactionErrorKind::CommitNotConfirmed)
        );
    }
    #[test]
    fn synthetic_layout_rejects_authority_fields_and_nul_before_bridge() {
        let selected = selected("dev08.fixture.create.v1");
        for wire in [br#"{"request_id":"r","scope_id":"fixture-tenant-a","idempotency_key":"k","expected_version":1,"input":{"value":7},"actor_id":"fixture-actor-a"}"#.as_slice(),br#"{"request_id":"r","scope_id":"fixture-tenant-a","idempotency_key":"k\u0000x","expected_version":1,"input":{"value":7}}"#] {assert!(validate_input(&selected,wire).is_err());}
    }
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) fn identity_bootstrap_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev10.fixture.bootstrap.consume.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"idempotency_key":{"type":"string","minLength":1,"maxLength":2048}},"required":["request_id","idempotency_key"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"session_id":{"type":"string","minLength":1,"maxLength":128},"version":{"type":"integer","minimum":1}},"required":["receipt_id","session_id","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev10.fixture.bootstrap.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev10.fixture.bootstrap.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev10.fixture.bootstrap.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev10.fixture.bootstrap.handler.v1",
            entry: HandlerEntry::IdentityBootstrap,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::bootstrap_session(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) fn identity_application_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev10.fixture.session.establish.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"idempotency_key":{"type":"string","minLength":1,"maxLength":2048}},"required":["request_id","idempotency_key"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"session_id":{"type":"string","minLength":1,"maxLength":128},"version":{"type":"integer","minimum":1}},"required":["receipt_id","session_id","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev10.fixture.establish.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev10.fixture.establish.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev10.fixture.establish.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev10.fixture.establish.handler.v1",
            entry: HandlerEntry::IdentityApplication,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::application_session(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) fn identity_revoke_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev10.fixture.session.revoke.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"idempotency_key":{"type":"string","minLength":1,"maxLength":2048}},"required":["request_id","idempotency_key"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"session_id":{"type":"string","minLength":1,"maxLength":128},"version":{"type":"integer","minimum":1}},"required":["receipt_id","session_id","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev10.fixture.revoke.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev10.fixture.revoke.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev10.fixture.revoke.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev10.fixture.revoke.handler.v1",
            entry: HandlerEntry::IdentityRevoke,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::revoke_session(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) fn identity_refresh_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev10.fixture.session.refresh.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"idempotency_key":{"type":"string","minLength":1,"maxLength":2048}},"required":["request_id","idempotency_key"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"session_id":{"type":"string","minLength":1,"maxLength":128},"version":{"type":"integer","minimum":1},"generation":{"type":"integer","minimum":1},"outcome":{"type":"string","enum":["ROTATED","REPLAY","REVOKED"]}},"required":["receipt_id","session_id","version","generation","outcome"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev10.fixture.refresh.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev10.fixture.refresh.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev10.fixture.refresh.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev10.fixture.refresh.handler.v1",
            entry: HandlerEntry::IdentityRefresh,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::refresh_session(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}

#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub(crate) fn mfa_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev11.fixture.mfa.execute.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":16384}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":16384},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev11.fixture.mfa.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev11.fixture.mfa.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev11.fixture.mfa.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev11.fixture.mfa.handler.v1",
            entry: HandlerEntry::Mfa,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::mfa(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}


#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub(crate) fn authority_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev12.fixture.authority.execute.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":16384}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":16384},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev12.fixture.authority.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev12.fixture.authority.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev12.fixture.authority.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev12.fixture.authority.handler.v1",
            entry: HandlerEntry::Mfa,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::authority(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}


#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub(crate) fn project_team_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev13.fixture.project-team.execute.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":16384}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":16384},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev13.fixture.project-team.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev13.fixture.project-team.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev13.fixture.project-team.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev13.fixture.project-team.handler.v1",
            entry: HandlerEntry::ProjectTeam,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::project_team(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}


#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub(crate) fn byob_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev14.fixture.byob.execute.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":16384}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":16384},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev14.fixture.byob.execute.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev14.fixture.byob.execute.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev14.fixture.byob.execute.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev14.fixture.byob.execute.handler.v1",
            entry: HandlerEntry::Byob,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::byob(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}


#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub(crate) fn byob_intake_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev14.fixture.byob.intake.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":16384}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":16384},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev14.fixture.byob.intake.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev14.fixture.byob.intake.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev14.fixture.byob.intake.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev14.fixture.byob.intake.handler.v1",
            entry: HandlerEntry::ByobIntake,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::SecretIntake,
        ExecutionKind::ProtectedMutation,
        PolicySpec::byob_intake(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}


#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub(crate) fn event_inbox_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev16.fixture.events.execute.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":16384}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":16384},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev16.fixture.events.execute.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev16.fixture.events.execute.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev16.fixture.events.execute.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev16.fixture.events.execute.handler.v1",
            entry: HandlerEntry::EventInbox,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::event_inbox(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}

#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub(crate) fn effect_outbox_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev17.fixture.effects.execute.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":16384}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":65536},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev17.fixture.effects.execute.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev17.fixture.effects.execute.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev17.fixture.effects.execute.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev17.fixture.effects.execute.handler.v1",
            entry: HandlerEntry::EffectOutbox,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::effect_outbox(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}

#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub(crate) fn rules_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev18.fixture.rules.execute.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":65536}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":65536},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev18.fixture.rules.execute.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev18.fixture.rules.execute.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev18.fixture.rules.execute.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev18.fixture.rules.execute.handler.v1",
            entry: HandlerEntry::Rules,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::rules(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}

#[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
pub(crate) fn automation_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev19.fixture.automation.execute.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":65536}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":65536},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev19.fixture.automation.execute.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev19.fixture.automation.execute.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev19.fixture.automation.execute.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev19.fixture.automation.execute.handler.v1",
            entry: HandlerEntry::Automation,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::automation(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) fn support_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev20.fixture.support.execute.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":65536}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":65536},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev20.fixture.support.execute.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev20.fixture.support.execute.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev20.fixture.support.execute.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev20.fixture.support.execute.handler.v1",
            entry: HandlerEntry::Support,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::support(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) fn op_auth_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev21.fixture.op.auth.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":65536}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":65536},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev21.fixture.op.auth.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev21.fixture.op.auth.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev21.fixture.op.auth.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev21.fixture.op.auth.handler.v1",
            entry: HandlerEntry::OpAuth,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::OpAuth,
        ExecutionKind::ProtectedMutation,
        PolicySpec::op_auth(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) fn op_case_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev21.fixture.op.case.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":65536}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":65536},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev21.fixture.op.case.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev21.fixture.op.case.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev21.fixture.op.case.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev21.fixture.op.case.handler.v1",
            entry: HandlerEntry::OpCase,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::OpCase,
        ExecutionKind::ProtectedMutation,
        PolicySpec::op_case(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) fn op_case_read_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev21.fixture.op.case.read.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":65536}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":65536},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev21.fixture.op.case.read.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev21.fixture.op.case.read.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev21.fixture.op.case.read.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev21.fixture.op.case.read.handler.v1",
            entry: HandlerEntry::OpCaseRead,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::OpCaseRead,
        ExecutionKind::ProtectedMutation,
        PolicySpec::op_case_read(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}

#[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
pub(crate) fn privacy_registration()
-> Result<super::registry::TrustedModuleRegistration, ExecutionError> {
    use super::{policy::PolicySpec, registry::*};
    const CHILD: &str = "dev22.fixture.privacy.execute.v1";
    const REQUEST: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"argument":{"type":"string","minLength":1,"maxLength":65536}},"required":["request_id","argument"],"additionalProperties":false}"#;
    const RESULT: &str = r#"{"type":"object","properties":{"request_id":{"type":"string","minLength":1,"maxLength":128},"scope_id":{"type":"string","minLength":1,"maxLength":128},"result":{"type":"object","properties":{"receipt_id":{"type":"string","minLength":1,"maxLength":128},"detail":{"type":"string","maxLength":65536},"counter":{"type":"integer","minimum":0},"version":{"type":"integer","minimum":1}},"required":["receipt_id","detail","counter","version"],"additionalProperties":false}},"required":["request_id","scope_id","result"],"additionalProperties":false}"#;
    let version: PositiveInteger = "1".parse().expect("constant");
    let schemas = SchemaBindings::new(
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Request,
            "dev22.fixture.privacy.execute.request#",
            REQUEST,
        )?,
        BoundSchema::compiled(
            CHILD,
            version.clone(),
            SchemaRole::Result,
            "dev22.fixture.privacy.execute.result#",
            RESULT,
        )?,
        BoundSchema::compiled(
            CHILD,
            version,
            SchemaRole::Error,
            "dev22.fixture.privacy.execute.error#",
            ERROR_SCHEMA,
        )?,
    )?;
    let execution = ExecutionContract::new(
        schemas,
        HandlerBinding {
            id: "dev22.fixture.privacy.execute.handler.v1",
            entry: HandlerEntry::Privacy,
        },
    )?;
    let key = CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(CHILD.to_owned())
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
        ContractVersion::parse_selector("1")
            .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?,
    );
    let descriptor = CommandDescriptor::new(
        key,
        "MOD-06",
        DispatchLane::Normal,
        ExecutionKind::ProtectedMutation,
        PolicySpec::privacy(),
        execution,
    )
    .map_err(|_| err(ExecutionErrorKind::BindingMismatch))?;
    TrustedModuleRegistration::new(descriptor).map_err(|_| err(ExecutionErrorKind::BindingMismatch))
}
