//! Public extension keys must survive edits by a matching reader.
//! Legacy spelling comes from the previous published records.
use corpospec_types::{entity::EntityCustom, people::IpBoundaries};
use serde_json::{Value, json};

macro_rules! check_forms {
    ($ty:ty, $current:ident, $legacy:ident, $other:expr) => {{
        let current = stringify!($current);
        let legacy = stringify!($legacy);
        for key in [legacy, current] {
            let mut input: Value = $other;
            input[key] = "private-marker".into();
            let typed: $ty = serde_json::from_value(input.clone()).unwrap();
            assert_eq!(typed.$current().unwrap(), Some("private-marker"));
            assert_eq!(serde_json::to_value(&typed).unwrap(), input);
            let yaml = serde_yaml::to_string(&typed).unwrap();
            let second: $ty = serde_yaml::from_str(&yaml).unwrap();
            assert_eq!(serde_json::to_value(second).unwrap(), input);
        }

        for other in ["private-marker", "conflict", ""] {
            let input = json!({ (current): "private-marker", (legacy): other });
            let err = serde_json::from_value::<$ty>(input.clone()).unwrap_err();
            assert!(!err.to_string().contains("private-marker"));
            let yaml = serde_yaml::to_string(&input).unwrap();
            assert!(serde_yaml::from_str::<$ty>(&yaml).is_err());
        }

        let mut typed: $ty = serde_json::from_value(json!({})).unwrap();
        assert_eq!(typed.$current().unwrap(), None);
        typed.$legacy = Some("old".into());
        typed.$current = Some("new".into());
        assert!(typed.$current().is_err());
        assert!(serde_json::to_value(&typed).is_err());
        assert!(serde_yaml::to_string(&typed).is_err());

        for (one, other) in [(legacy, current), (current, legacy)] {
            let doc = json!({ (one): "text", (other): null });
            let decoded: $ty = serde_json::from_value(doc).unwrap();
            assert_eq!(serde_json::to_value(decoded).unwrap(), json!({ (one): "text" }));
        }
    }};
}

#[test]
fn operating_relationship_preserves_the_original_key_and_other_fields() {
    check_forms!(
        EntityCustom,
        relationship_to_operating_entity,
        relationship_to_unstarter,
        json!({"primary_role":"Supplier", "geschaeftsfuehrer":["Example"]})
    );
}

#[test]
fn employer_assignment_preserves_the_original_key_and_other_fields() {
    check_forms!(
        IpBoundaries,
        employer_work,
        unstarter_work,
        json!({"own_company_work":"Personal projects","template":"legal/contracts/template"})
    );
}
