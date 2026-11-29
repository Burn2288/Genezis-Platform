use std::{collections::BTreeMap, fmt};

use serde::Deserialize;
use serde::de::{Error, MapAccess, Visitor};
use serde_json::value::RawValue;

use super::ManifestError;

pub(super) enum Node {
    Number(String),
    String(String),
    Object(BTreeMap<String, Node>),
    Array(Vec<Node>),
    Other,
}

pub(super) fn parse(input: &[u8]) -> Result<Node, ManifestError> {
    let raw: &RawValue = serde_json::from_slice(input).map_err(|_| ManifestError::InvalidJson)?;
    node(raw)
}

fn node(raw: &RawValue) -> Result<Node, ManifestError> {
    match raw.get().as_bytes().first() {
        Some(b'{') => {
            let mut decoder = serde_json::Deserializer::from_str(raw.get());
            let mut visitor = ObjectVisitor { duplicate: false };
            let value = serde::de::Deserializer::deserialize_map(&mut decoder, &mut visitor)
                .map_err(|_| {
                    if visitor.duplicate {
                        ManifestError::DuplicateKey
                    } else {
                        ManifestError::InvalidJson
                    }
                })?;
            decoder.end().map_err(|_| ManifestError::InvalidJson)?;
            Ok(Node::Object(value))
        }
        Some(b'[') => {
            let values: Vec<&RawValue> =
                serde_json::from_str(raw.get()).map_err(|_| ManifestError::InvalidJson)?;
            values
                .into_iter()
                .map(node)
                .collect::<Result<_, _>>()
                .map(Node::Array)
        }
        Some(b'"') => serde_json::from_str(raw.get())
            .map(Node::String)
            .map_err(|_| ManifestError::InvalidJson),
        Some(b'-' | b'0'..=b'9') => Ok(Node::Number(raw.get().to_owned())),
        _ => Ok(Node::Other),
    }
}

struct ObjectVisitor {
    duplicate: bool,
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
                self.duplicate = true;
                return Err(A::Error::custom("duplicate key"));
            }
            let raw = map.next_value::<&RawValue>()?;
            match node(raw) {
                Ok(value) => {
                    values.insert(key, value);
                }
                Err(ManifestError::DuplicateKey) => {
                    self.duplicate = true;
                    return Err(A::Error::custom("duplicate key"));
                }
                Err(_) => return Err(A::Error::custom("invalid JSON")),
            }
        }
        Ok(values)
    }
}
