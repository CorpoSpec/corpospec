//! The shared visitor reports declarations. Layer 3 and graph consumers
//! independently decide whether they resolve to records in this checkout.
use corpospec_validate::{
    layers::layer3_cross_references, schemas::all_schemas, visit_references, yaml::Budget,
};
use serde_json::{Value, json};

fn links(schema: &Value, value: &Value) -> Vec<(String, String, Vec<String>)> {
    let mut links = vec![];
    visit_references(schema, value, |field, raw, targets| {
        links.push((
            field.to_owned(),
            raw.to_owned(),
            targets.iter().map(|t| (*t).to_owned()).collect(),
        ));
    });
    links.sort();
    links
}

#[test]
fn annotated_fields_preserve_indices_polymorphism_and_sentinels() {
    let schema = json!({
        "properties":{
            "id":{"x-corpospec-ref":["self"]},
            "rows":{"type":"array","items":{"$ref":"#/$defs/Row"}},
            "memo":{"type":"string"}
        },
        "$defs":{
            "Row":{"properties":{
                "party":{"anyOf":[{"$ref":"#/$defs/PathRef"},{"type":"null"}],"x-corpospec-ref":["customer","vendor"]},
                "files":{"type":"array","items":{"$ref":"#/$defs/PathRef"},"x-corpospec-ref":["artefact"]},
                "template":{"$ref":"#/$defs/PathRef","x-corpospec-ref":["bdr","artefact"]}
            }},
            "PathRef":{"type":"string"}
        }
    });
    let data = Budget::default()
        .parse(
            br#"
id: market/sample
rows:
  - &first
    party: partners/vendor
    files: [files/order.pdf, files/receipt.pdf]
  - *first
  - party: null
    template: external:governance/decisions/x
memo: partners/vendor
custom: {party: partners/vendor}
"#,
        )
        .unwrap();
    let found = links(&schema, &data);
    assert_eq!(found.len(), 8);
    assert_eq!(
        found[0],
        ("id".into(), "market/sample".into(), vec!["self".into()])
    );
    assert_eq!(
        found[1],
        (
            "rows[0].files[0]".into(),
            "files/order.pdf".into(),
            vec!["artefact".into()]
        )
    );
    assert_eq!(
        found[5],
        (
            "rows[1].files[1]".into(),
            "files/receipt.pdf".into(),
            vec!["artefact".into()]
        )
    );
    assert_eq!(
        found[6],
        (
            "rows[1].party".into(),
            "partners/vendor".into(),
            vec!["customer".into(), "vendor".into()]
        )
    );
    assert_eq!(
        found[7],
        (
            "rows[2].template".into(),
            "external:governance/decisions/x".into(),
            vec!["bdr".into(), "artefact".into()]
        )
    );
}

#[test]
fn only_the_active_sponsorship_variant_has_an_entity_reference() {
    let schemas = all_schemas();
    let schema = &schemas["sponsorship"];
    let mut value =
        json!({"sponsor":{"kind":"external","name":"Example","entity_id":"entity/ghost"}});
    assert!(links(schema, &value).is_empty());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("creator/sponsorships/sample.yaml");
    let (errors, _) = layer3_cross_references(&[(path.clone(), value.clone())], dir.path());
    assert!(errors.is_empty(), "{errors:?}");
    value["sponsor"]["kind"] = json!("entity_ref");
    assert_eq!(links(schema, &value)[0].0, "sponsor.entity_id");
    let (errors, _) = layer3_cross_references(&[(path, value)], dir.path());
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("sponsor.entity_id"));
}

#[test]
fn local_reference_cycles_stop_at_the_same_value_and_recurse_at_child_values() {
    let schema = json!({
        "$ref":"#/$defs/A~1B",
        "$defs":{
            "A/B":{"$ref":"#/$defs/Other", "properties":{
                "next":{"$ref":"#/$defs/A~1B"},
                "untyped":{"$ref":"https://example.invalid/never-fetch"},
                "also":{"$ref":"#/$defs/Missing"}
            }},
            "Other":{"$ref":"#/$defs/A~1B","properties":{"person":{"x-corpospec-ref":["person"]}}}
        }
    });
    let data = json!({"person":"people/team/a","next":{"person":"people/team/b"},"untyped":"people/team/c","also":"people/team/d"});
    let found = links(&schema, &data);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].0, "next.person");
    assert_eq!(found[1].0, "person");
}

#[test]
fn map_keys_are_unambiguous_and_repeated_rules_do_not_repeat_fields() {
    let reference = json!({"x-corpospec-ref":["person"]});
    let schema = json!({"properties":{
      "named":{"properties":{"plain":reference},"additionalProperties":{"allOf":[reference,reference]}},
      "assigned":{"type":"object","additionalProperties":{"type":"string"},"x-corpospec-ref":["role"]},
      "choices":{"items":{"anyOf":[{"$ref":"#/$defs/MayLink"},{"type":"null"}]}}
    },"$defs":{"MayLink":{"oneOf":[
        {"required":["value","kind"],"properties":{"kind":{"enum":["ref","link"]},"value":reference}},
        {"required":["value","kind"],"properties":{"kind":{"const":"text"},"value":{"type":"string"}}}
    ]}}});
    let value = json!({
        "named":{"plain":"people/team/a","a.b":"people/team/b","key[1]":"people/team/c"},
        "assigned":{"east":"people/roles/owner"},
        "choices":[null,{"kind":"text","value":"people/team/d"},{"kind":"link","value":"people/team/e"}]
    });
    let fields = links(&schema, &value)
        .into_iter()
        .map(|(key, _, _)| key)
        .collect::<Vec<_>>();
    assert_eq!(
        fields,
        [
            "assigned.east",
            "choices[2].value",
            "named.plain",
            r#"named["a.b"]"#,
            r#"named["key[1]"]"#
        ]
    );
}

#[test]
fn malformed_nested_arrays_do_not_invent_additional_edges() {
    let schema = json!({"properties":{
        "owners":{"type":"array","items":{"type":"string"},"x-corpospec-ref":["person"]},
        "covered":{"oneOf":[{"type":"string","x-corpospec-ref":["person"]},{"type":"string"}]}
    }});
    let value = json!({
        "owners":[["people/team/not-a-scalar"],"people/team/a"],
        "covered":"people/team/ambiguous"
    });
    let found = links(&schema, &value);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "owners[1]");
}

#[test]
fn an_alias_has_the_schema_of_the_declaring_file_even_with_a_misleading_id() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let entries = [
        (
            root.join("creator/sponsorships/sample.yaml"),
            json!({"sponsor":{"kind":"entity_ref","entity_id":"entity/partner"}}),
        ),
        (
            root.join("people/team/partner.yaml"),
            json!({"id":"entity/partner"}),
        ),
    ];
    let (errors, _) = layer3_cross_references(&entries, root);
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("sponsor.entity_id") && errors[0].contains("person"));
}
