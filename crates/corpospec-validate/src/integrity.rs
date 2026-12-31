//! Payload checks for records carrying a content hash. This detects drift
//! relative to a supplied digest. Authenticating its origin requires a trusted
//! source outside the edited document.
use ring::digest::{SHA256, digest};
use serde_json::Value;
use std::fmt::Write as _;

/// Compact UTF-8 JSON with lexicographically sorted object keys, original array
/// order and the top-level content_hash omitted. Use the same decoded values as
/// validation, without reserializing optional fields through a domain struct.
pub fn content_hash(value: &Value) -> Option<String> {
    let mut payload = value.clone();
    payload.as_object_mut()?.remove("content_hash");
    payload.sort_all_objects();
    let bytes = serde_json::to_vec(&payload).ok()?;
    let mut out = String::from("sha256:");
    for byte in digest(&SHA256, &bytes).as_ref() {
        write!(out, "{byte:02x}").ok()?;
    }
    Some(out)
}

/// Compare a record with its declared digest, accepting the legacy bare hex form.
pub fn matches(value: &Value) -> bool {
    let Some(actual) = value.get("content_hash").and_then(Value::as_str) else {
        return false;
    };
    content_hash(value).is_some_and(|expected| {
        actual == expected || Some(actual) == expected.strip_prefix("sha256:")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stable_across_mapping_order_but_sensitive_to_nested_data_and_list_order() {
        let mut v = json!({"a":[1,2],"b":{"content_hash":"nested","c":"café"}});
        v["content_hash"] = content_hash(&v).unwrap().into();
        assert!(matches(&v));
        let other = json!({"b":{"c":"café","content_hash":"nested"},"a":[1,2]});
        assert_eq!(content_hash(&v), content_hash(&other));
        v["b"]["content_hash"] = "changed".into();
        assert!(!matches(&v));
        v["b"]["content_hash"] = "nested".into();
        v["a"] = json!([2, 1]);
        assert!(!matches(&v));
        assert_eq!(
            content_hash(&json!({})).unwrap(),
            "sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"
        );
        assert_eq!(content_hash(&json!(null)), None);
    }
}
