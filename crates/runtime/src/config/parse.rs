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
    fn visit_i64<E: Error>(self, _: i64) -> Result<Node, E> {
        self.number()
    }
    fn visit_u64<E: Error>(self, _: u64) -> Result<Node, E> {
        self.number()
    }
    fn visit_f64<E: Error>(self, _: f64) -> Result<Node, E> {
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
    // Preserve lexical decimal numbers before serde's f64 conversion. Strings and
    // escaped keys cannot impersonate numbers. serde remains the syntax parser.
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut numbers = VecDeque::new();
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
        } else if bytes[i] == b'-' || bytes[i].is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len()
                && (bytes[i].is_ascii_digit()
                    || matches!(bytes[i], b'.' | b'e' | b'E' | b'+' | b'-'))
            {
                i += 1;
            }
            numbers.push_back(input[start..i].to_owned());
        } else {
            i += 1;
        }
    }
    let mut state = State {
        numbers,
        duplicate: false,
    };
    let mut decoder = serde_json::Deserializer::from_str(input);
    let value = Seed(&mut state).deserialize(&mut decoder);
    let value = value.map_err(|_| {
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
    Ok(value)
}
