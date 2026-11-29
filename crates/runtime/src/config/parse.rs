use super::{ConfigError, ConfigErrorCode};
use serde::de::{DeserializeSeed, Error, MapAccess, SeqAccess, Visitor};
use std::{
    collections::{BTreeMap, VecDeque},
    fmt,
};

#[derive(Debug)]
pub(super) enum Node {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Node>),
    Object(BTreeMap<String, Node>),
}
struct State {
    numbers: VecDeque<String>,
    duplicate: bool,
}
struct Seed<'a>(&'a mut State);
impl<'de> DeserializeSeed<'de> for Seed<'_> {
    type Value = Node;
    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<Node, D::Error> {
        d.deserialize_any(self)
    }
}
impl<'de> Visitor<'de> for Seed<'_> {
    type Value = Node;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("JSON configuration")
    }
    fn visit_unit<E: Error>(self) -> Result<Node, E> {
        Ok(Node::Null)
    }
    fn visit_bool<E: Error>(self, v: bool) -> Result<Node, E> {
        Ok(Node::Bool(v))
    }
    fn visit_str<E: Error>(self, v: &str) -> Result<Node, E> {
        Ok(Node::String(v.to_owned()))
    }
    fn visit_string<E: Error>(self, v: String) -> Result<Node, E> {
        Ok(Node::String(v))
    }
    fn visit_u64<E: Error>(self, neutral: u64) -> Result<Node, E> {
        if neutral != 0 {
            return Err(E::custom("number token invariant"));
        }
        self.number()
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Node, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = a.next_element_seed(Seed(&mut *self.0))? {
            values.push(value);
        }
        Ok(Node::Array(values))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Node, A::Error> {
        let mut values = BTreeMap::new();
        while let Some(key) = a.next_key::<String>()? {
            if values.contains_key(&key) {
                self.0.duplicate = true;
                return Err(A::Error::custom("duplicate"));
            }
            values.insert(key, a.next_value_seed(Seed(&mut *self.0))?);
        }
        Ok(Node::Object(values))
    }
}
impl Seed<'_> {
    fn number<E: Error>(self) -> Result<Node, E> {
        self.0
            .numbers
            .pop_front()
            .map(Node::Number)
            .ok_or_else(|| E::custom("number token"))
    }
}

pub(super) fn document(input: &str) -> Result<Node, ConfigError> {
    // RawValue validates the complete token without a numeric conversion. The
    // duplicate-aware structural decoder sees only zero placeholders. Original
    // tokens remain typed Node::Number values; JSON strings/objects cannot spoof
    // either a number or serde_json's arbitrary_precision private marker.
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut numbers = VecDeque::new();
    let mut neutral = Vec::with_capacity(bytes.len());
    while i < bytes.len() {
        let start = i;
        if bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            neutral.extend_from_slice(&bytes[start..i]);
        } else if bytes[i] == b'-' || bytes[i].is_ascii_digit() {
            i += 1;
            while i < bytes.len()
                && (bytes[i].is_ascii_digit()
                    || matches!(bytes[i], b'.' | b'e' | b'E' | b'+' | b'-'))
            {
                i += 1;
            }
            let token = &input[start..i];
            let raw: &serde_json::value::RawValue = serde_json::from_str(token)
                .map_err(|_| ConfigError::new(ConfigErrorCode::InvalidJson, None))?;
            numbers.push_back(raw.get().to_owned());
            neutral.push(b'0');
        } else {
            neutral.push(bytes[i]);
            i += 1;
        }
    }
    let mut state = State {
        numbers,
        duplicate: false,
    };
    let mut decoder = serde_json::Deserializer::from_slice(&neutral);
    let value = Seed(&mut state).deserialize(&mut decoder).map_err(|_| {
        ConfigError::new(
            if state.duplicate {
                ConfigErrorCode::DuplicateKey
            } else {
                ConfigErrorCode::InvalidJson
            },
            None,
        )
    })?;
    decoder
        .end()
        .map_err(|_| ConfigError::new(ConfigErrorCode::InvalidJson, None))?;
    if !state.numbers.is_empty() {
        return Err(ConfigError::new(ConfigErrorCode::InvalidJson, None));
    }
    Ok(value)
}
