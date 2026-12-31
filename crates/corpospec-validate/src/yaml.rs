//! Bounded YAML decoding for executable inputs. Callers must also cap file reads.

mod precision;

use crate::{ValidationError, ValidationResult};
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

// A small YAML file can expand to a large tree through aliases. Charge every
// expanded node and string before storing it. Reject duplicate and non-string
// keys instead of silently merging them during JSON conversion.
pub struct Budget(usize);

impl Default for Budget {
    fn default() -> Self {
        Self(16 * 1024 * 1024)
    }
}

impl Budget {
    /// Limit cumulative decoded strings and node charges across a repository.
    pub fn with_limit(bytes: usize) -> Self {
        Self(bytes)
    }

    /// Share a budget across all source documents for a run.
    pub fn parse(&mut self, bytes: &[u8]) -> ValidationResult<Value> {
        // Suppress parser details, which may contain company data.
        let value = self
            .deserialize(serde_yaml::Deserializer::from_slice(bytes))
            .map_err(|_| {
                ValidationError::msg("Check the source YAML, duplicate keys and expansion limits.")
            })?;
        if !precision::check(bytes, &value) {
            return Err(ValidationError::msg(
                "A decimal loses precision during decoding. Use fewer significant digits or scaled integers.",
            ));
        }
        Ok(value)
    }

    fn charge<E: de::Error>(&mut self, amount: usize) -> Result<(), E> {
        self.0 = self
            .0
            .checked_sub(amount)
            .ok_or_else(|| E::custom("expansion limit"))?;
        Ok(())
    }
}

impl<'de> DeserializeSeed<'de> for &mut Budget {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        self.charge(64)?;
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for &mut Budget {
    type Value = Value;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a YAML value with string keys")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut object = serde_json::Map::new();
        while let Some(key) = map.next_key_seed(&mut *self)? {
            let Value::String(key) = key else {
                return Err(de::Error::custom("non-string key"));
            };
            if object.contains_key(&key) {
                return Err(de::Error::custom("duplicate key"));
            }
            object.insert(key, map.next_value_seed(&mut *self)?);
        }
        Ok(Value::Object(object))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element_seed(&mut *self)? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Value, E> {
        self.charge(value.len())?;
        Ok(Value::from(value))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }
    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }
    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Value, E> {
        serde_json::Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| E::custom("non-finite number"))
    }
    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(value.into())
    }
    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charges_aliases_and_multiple_documents_against_the_same_budget() {
        let yaml = b"[&name example, *name]";
        let mut budget = Budget(3 * 64 + 2 * "example".len());
        assert_eq!(
            budget.parse(yaml).expect("two strings"),
            serde_json::json!(["example", "example"])
        );
        assert!(budget.parse(b"1").is_err());
        assert!(Budget(3 * 64 + "example".len()).parse(yaml).is_err());
    }
}
