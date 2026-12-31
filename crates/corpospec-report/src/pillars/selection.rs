//! Restrict a direct-link requirement to a closed, public schema choice.
//! Never expose company data in a rule, including on malformed input.
use anyhow::{Result, ensure};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Ord, PartialOrd, Eq, PartialEq, Serialize)]
pub(super) struct Condition {
    field: String,
    value: String,
}

#[derive(Debug, Serialize)]
pub struct Selection {
    #[serde(flatten)]
    condition: Condition,
    pub total: usize,
    /// Absent and explicit null both mean unknown, including for booleans.
    pub unspecified: usize,
}

fn token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

// Return None if any alternative permits an open string, a compound value
// or an unrecognised shape. Inspect only the generated schema, never data.
fn accepts(root: &Value, schema: &Value, choice: &str, depth: u8) -> Option<bool> {
    let next = depth.checked_sub(1)?;
    if let Some(reference) = schema["$ref"].as_str() {
        let local = reference.strip_prefix("#/$defs/")?;
        return accepts(root, root["$defs"].get(local)?, choice, next);
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(options) = schema[key].as_array() {
            return options.iter().try_fold(false, |found, option| {
                Some(accepts(root, option, choice, next)? || found)
            });
        }
    }
    let kind = &schema["type"];
    if kind == "null" {
        return Some(false);
    }
    if kind == "boolean"
        || kind.as_array().is_some_and(|items| {
            items.iter().any(|k| k == "boolean")
                && items.iter().all(|k| k == "boolean" || k == "null")
        })
    {
        return Some(matches!(choice, "true" | "false"));
    }
    if let Some(value) = schema.get("const") {
        return Some(value.as_str()? == choice);
    }
    let values = schema["enum"].as_array()?;
    values
        .iter()
        .all(|v| v.is_string() || v.is_null())
        .then(|| values.iter().any(|v| v == choice))
}

impl Condition {
    pub(super) fn parse(root: &Value, input: &str) -> Result<Self> {
        let (field, value) = input.split_once('=').unwrap_or_default();
        ensure!(
            token(field)
                && token(value)
                && accepts(root, &root["properties"][field], value, 12) == Some(true),
            "Use a top-level enum choice or boolean from the source schema, such as [calculation=survey_response_rate]."
        );
        Ok(Self {
            field: field.to_owned(),
            value: value.to_owned(),
        })
    }

    pub(super) fn selection(self, total: usize) -> Selection {
        Selection {
            condition: self,
            total,
            unspecified: 0,
        }
    }
}

impl Selection {
    pub(super) fn includes(&mut self, record: &Value) -> bool {
        let expected = &self.condition.value;
        match &record[&self.condition.field] {
            Value::String(value) => value == expected,
            Value::Bool(value) => expected == if *value { "true" } else { "false" },
            Value::Null => {
                self.unspecified += 1;
                false
            }
            _ => false,
        }
    }

    pub(super) fn summary(&self, selected: usize) -> String {
        format!(
            "{selected} selected from {} records. {} had no value for {}.",
            self.total, self.unspecified, self.condition.field
        )
    }

    pub(super) fn label(&self) -> String {
        format!("[{}={}]", self.condition.field, self.condition.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_closed_public_choices_including_optional_booleans() {
        let schema = json!({
            "properties":{
                "active":{"type":["boolean","null"]},
                "state":{"$ref":"#/$defs/State"},
                "free":{"anyOf":[{"const":"known"},{"type":"string"}]},
                "loop":{"$ref":"#/$defs/Loop"}
            },
            "$defs":{
                "State":{"oneOf":[{"enum":["retired","sold"]},{"const":"open"}]},
                "Loop":{"$ref":"#/$defs/Loop"}
            }
        });
        let mut selected = Condition::parse(&schema, "active=false")
            .unwrap()
            .selection(4);
        for record in [json!({}), json!({"active":null}), json!({"active":true})] {
            assert!(!selected.includes(&record));
        }
        assert!(selected.includes(&json!({"active":false})));
        assert_eq!(selected.unspecified, 2);
        for input in ["state=open", "state=retired"] {
            assert!(Condition::parse(&schema, input).is_ok());
        }
        for input in [
            "loop=known",
            "free=known",
            "state=unknown",
            "state=Open",
            "active=0",
            "active=null",
            "active=False",
            "state=open]",
        ] {
            assert!(Condition::parse(&schema, input).is_err());
        }
    }
}
