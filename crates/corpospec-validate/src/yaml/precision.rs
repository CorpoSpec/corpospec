//! Compare the spelling of numeric scalars to the decoded decimal.
//! Only run after the bounded pass. Reuse its shape to request source strings
//! at float leaves, including flow-style maps, tagged scalars and aliases.
use serde::de::{self, Deserialize, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

pub(super) fn check(bytes: &[u8], value: &Value) -> bool {
    !has_float(value)
        || Source(value)
            .deserialize(serde_yaml::Deserializer::from_slice(bytes))
            .is_ok()
}

fn has_float(value: &Value) -> bool {
    match value {
        Value::Array(values) => values.iter().any(has_float),
        Value::Object(map) => map.values().any(has_float),
        _ => value.is_f64(),
    }
}

/// Signed digits without insignificant zeroes and the decimal exponent.
/// Avoid raising 10 to an input-controlled power.
fn parts(s: &str) -> Option<(bool, String, i64)> {
    let sign = s.starts_with('-');
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    let (mantissa, exponent) = match s.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i64>().ok()?),
        None => (s, 0),
    };
    let (left, right) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{left}{right}");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return Some((false, String::new(), 0));
    }
    let short = digits.trim_end_matches('0');
    let exponent = exponent
        .checked_sub(right.len() as i64)?
        .checked_add((digits.len() - short.len()) as i64)?;
    Some((sign, short.to_owned(), exponent))
}

struct Source<'a>(&'a Value);

impl<'de> DeserializeSeed<'de> for Source<'_> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, de: D) -> Result<(), D::Error> {
        match self.0 {
            Value::Object(_) => de.deserialize_map(self),
            Value::Array(_) => de.deserialize_seq(self),
            Value::Number(n) if n.is_f64() => {
                let raw = String::deserialize(de)?;
                if parts(&raw).is_some_and(|p| Some(p) == parts(&n.to_string())) {
                    Ok(())
                } else {
                    Err(de::Error::custom("inexact decimal"))
                }
            }
            _ => de::IgnoredAny::deserialize(de).map(drop),
        }
    }
}

impl<'de> Visitor<'de> for Source<'_> {
    type Value = ();
    fn expecting(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        out.write_str("the same document structure")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(key) = map.next_key::<String>()? {
            let item = self
                .0
                .get(&key)
                .ok_or_else(|| de::Error::custom("unexpected key"))?;
            map.next_value_seed(Source(item))?;
        }
        Ok(())
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let items = self
            .0
            .as_array()
            .ok_or_else(|| de::Error::custom("expected list"))?;
        for item in items {
            seq.next_element_seed(Source(item))?
                .ok_or_else(|| de::Error::custom("missing item"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::yaml::Budget;

    #[test]
    fn exact_decimals_support_alternative_spellings_and_quoted_text() {
        for s in [
            "1.0",
            "1e-9",
            "+1.2500",
            "-0.00",
            ".375",
            "2.300e+1",
            "!!float 5",
            "0.1",
            "1.0000000000000000000000000000000000000",
        ] {
            let yaml = format!(
                "x: &row {{ amount: {s}, note: '1.0000000000000000001', missing: null }}\ny: [*row, 2]"
            );
            assert!(Budget::default().parse(yaml.as_bytes()).is_ok(), "{s}");
        }
    }

    #[test]
    fn reject_values_that_would_be_rounded_before_domain_checks() {
        for s in [
            "9999999.123456789",
            "1.000000000000000001",
            "1e-450",
            "9007199254740993.0",
            "-0.00000000000000000001e-500",
        ] {
            let yaml = format!("x: [{{ secret: {s} }}]");
            let err = Budget::default()
                .parse(yaml.as_bytes())
                .unwrap_err()
                .to_string();
            assert!(!err.contains("secret") && !err.contains(s));
        }
    }
}
