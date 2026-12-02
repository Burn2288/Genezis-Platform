use std::{collections::BTreeMap, fmt};

use serde::de::{Error, MapAccess, Visitor};
use serde_json::value::RawValue;

use super::{FILE_FIELDS, ManifestError, ROOT_FIELDS};

pub(super) enum Node {
    Number(String),
    String(String),
    Object(BTreeMap<String, Node>),
    Array(Vec<Node>),
    Other,
}

#[derive(Clone, Copy)]
enum Level {
    Root,
    Files,
    Entry,
    Scalar,
}

pub(super) fn parse(input: &[u8]) -> Result<Node, ManifestError> {
    // Bound structural nesting BEFORE any library/raw decoding. Strings and
    // escaped quotes do not contribute nesting. The closed schema allows only
    // root object -> files array -> entry object -> scalar; no deep recursion
    // or recursively constructed unknown value can reach Node or RawValue.
    let (mut depth, mut in_string, mut escaped) = (0usize, false, false);
    for &b in input {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
        } else {
            match b {
                b'"' => in_string = true,
                b'{' | b'[' => {
                    depth += 1;
                    if depth > 3 {
                        return Err(ManifestError::Schema);
                    }
                }
                b'}' | b']' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    let raw: &RawValue = serde_json::from_slice(input).map_err(|_| ManifestError::InvalidJson)?;
    node(raw, Level::Root)
}

fn node(raw: &RawValue, level: Level) -> Result<Node, ManifestError> {
    match (level, raw.get().as_bytes().first()) {
        (Level::Root | Level::Entry, Some(b'{')) => {
            let mut decoder = serde_json::Deserializer::from_str(raw.get());
            let mut visitor = ObjectVisitor {
                level,
                failure: None,
            };
            let value = serde::de::Deserializer::deserialize_map(&mut decoder, &mut visitor)
                .map_err(|_| visitor.failure.unwrap_or(ManifestError::InvalidJson))?;
            decoder.end().map_err(|_| ManifestError::InvalidJson)?;
            Ok(Node::Object(value))
        }
        (Level::Files, Some(b'[')) => {
            let values: Vec<&RawValue> =
                serde_json::from_str(raw.get()).map_err(|_| ManifestError::InvalidJson)?;
            values
                .into_iter()
                .map(|raw| node(raw, Level::Entry))
                .collect::<Result<_, _>>()
                .map(Node::Array)
        }
        (Level::Scalar, Some(b'"')) => serde_json::from_str(raw.get())
            .map(Node::String)
            .map_err(|_| ManifestError::InvalidJson),
        (Level::Scalar, Some(b'-' | b'0'..=b'9')) => Ok(Node::Number(raw.get().to_owned())),
        (Level::Scalar, Some(b'{' | b'[')) => Err(ManifestError::Schema),
        (Level::Scalar, _) => Ok(Node::Other),
        _ => Err(ManifestError::Schema),
    }
}

struct ObjectVisitor {
    level: Level,
    failure: Option<ManifestError>,
}
impl<'de> Visitor<'de> for &mut ObjectVisitor {
    type Value = BTreeMap<String, Node>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("closed manifest object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut values = BTreeMap::new();
        while let Some(key) = map.next_key::<String>()? {
            if values.contains_key(&key) {
                self.failure = Some(ManifestError::DuplicateKey);
                return Err(A::Error::custom("duplicate key"));
            }
            let allowed = match self.level {
                Level::Root => ROOT_FIELDS,
                _ => FILE_FIELDS,
            };
            if !allowed.contains(&key.as_str()) {
                self.failure = Some(ManifestError::Schema);
                return Err(A::Error::custom("unknown field"));
            }
            let level = if matches!(self.level, Level::Root) && key == "files" {
                Level::Files
            } else {
                Level::Scalar
            };
            let raw = map.next_value::<&RawValue>()?;
            match node(raw, level) {
                Ok(value) => {
                    values.insert(key, value);
                }
                Err(error) => {
                    self.failure = Some(error);
                    return Err(A::Error::custom("invalid manifest value"));
                }
            }
        }
        Ok(values)
    }
}
