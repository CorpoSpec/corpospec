#![cfg(feature = "evidence")]

use corpospec_ontology::evidence::*;
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};
use serde_json::{Value, json};
use std::fmt::Write as _;

const TODAY: &str = "2026-10-14";

fn case() -> (Policy, Expected, Bundle) {
    macro_rules! load {
        ($file:literal) => {
            serde_json::from_str(include_str!(concat!(
                "../../../examples/flows/close/creator-",
                $file,
                ".json"
            )))
            .unwrap()
        };
    }
    (load!("trust"), load!("events"), load!("observations"))
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, n| {
        write!(s, "{n:02x}").unwrap();
        s
    })
}

// A fresh test authority votes independently of the two frozen statements.
// Keep key material in memory and sign the bytes actually presented.
fn third(
    policy: &mut Policy,
    bundle: &mut Bundle,
    edit: impl FnOnce(&mut Value),
    encode: impl FnOnce(Value) -> String,
) {
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
    let mut authority = policy.authorities[0].clone();
    authority.id = "delivery".into();
    authority.organization = "publisher".into();
    authority.public_key_hex = hex(key.public_key().as_ref());
    let mut data: Value = serde_json::from_str(&bundle.envelopes[0].payload).unwrap();
    data["source"] = json!(authority.id);
    edit(&mut data);
    let payload = encode(data);
    let signature_hex = hex(key.sign(payload.as_bytes()).as_ref());
    bundle.envelopes.push(Envelope {
        source: authority.id.clone(),
        payload,
        signature_hex,
    });
    policy.authorities.push(authority);
}

#[test]
fn agreement_is_order_independent_and_requires_a_vote_on_every_event() {
    let (p, e, mut b) = case();
    let report = p.verify(&e, &b, TODAY).unwrap();
    assert!(report.passed);
    assert_eq!(report.checks.len(), 2);
    b.envelopes.reverse();
    let reversed = p.verify(&e, &b, TODAY).unwrap();
    assert_eq!(
        serde_json::to_value(report).unwrap(),
        serde_json::to_value(reversed).unwrap()
    );
    b.envelopes.pop();
    assert!(!p.verify(&e, &b, TODAY).unwrap().passed);
    b.envelopes.clear();
    assert!(!p.verify(&e, &b, TODAY).unwrap().passed);
}

#[test]
fn a_separately_signed_minority_dispute_or_extra_event_blocks_close() {
    for field in [
        "quantity", "subject", "amount", "date", "account", "currency", "id",
    ] {
        let (mut p, e, mut b) = case();
        third(
            &mut p,
            &mut b,
            |v| {
                let rows = &mut v["observations"];
                match field {
                    "quantity" => rows[0]["event"][field] = json!(2),
                    "subject" => rows[0]["event"][field] = json!("product/other"),
                    "amount" => rows[1]["event"]["posting"][field] = json!(-1850000),
                    "date" => rows[1]["event"]["posting"][field] = json!("2026-10-11"),
                    "account" => rows[1]["event"]["posting"][field] = json!("reserve"),
                    "currency" => rows[1]["event"]["posting"][field] = json!("EUR"),
                    "id" => rows[0]["event"][field] = json!("unplanned"),
                    _ => unreachable!(),
                }
            },
            |v| v.to_string(),
        );
        let r = p.verify(&e, &b, TODAY).unwrap();
        assert!(!r.passed, "{field}");
        assert!(r.checks.iter().all(|c| c.confirmed_by.len() >= 2));
        if field == "id" {
            assert_eq!(r.unexpected, ["unplanned"]);
        } else {
            assert!(
                r.checks
                    .iter()
                    .any(|c| c.contradicted_by == ["delivery"] && !c.passed)
            );
        }
    }
}

#[test]
fn signed_but_out_of_scope_or_ambiguous_statements_are_invalid() {
    for fixture in 0..10 {
        let (mut p, e, mut b) = case();
        third(
            &mut p,
            &mut b,
            |v| match fixture {
                0 => v["source"] = json!("settlement"),
                1 => v["book"] = json!("other-book"),
                2 => v["start"] = json!("2026-06-30"),
                3 => v["observations"][0]["reference"] = v["observations"][1]["reference"].clone(),
                4 => v["observations"][1]["event"] = v["observations"][0]["event"].clone(),
                5 => v["observations"][0]["event"]["entity"] = json!("entity/other"),
                6 => v["observations"][0]["event"]["date"] = json!("2026-02-31"),
                7 => v["observations"][0]["event"]["approved"] = json!(true),
                8 => v["observations"][0] = json!(["ref", v["observations"][0]["event"]]),
                _ => {}
            },
            |v| {
                if fixture == 9 {
                    v.to_string()
                        .replacen('{', r#"{"book":"creator-campaign","#, 1)
                } else {
                    v.to_string()
                }
            },
        );
        assert!(p.verify(&e, &b, TODAY).is_err(), "fixture {fixture}");
    }
}

#[test]
fn repeated_or_relabelled_authorities_are_never_independent_votes() {
    for fixture in 0..9 {
        let (mut p, mut e, mut b) = case();
        match fixture {
            0 => p.authorities[1].organization = p.authorities[0].organization.clone(),
            1 => p.authorities[1].public_key_hex = p.authorities[0].public_key_hex.to_uppercase(),
            2 => p.quorum = 1,
            3 => p.quorum = 3,
            4 => b.envelopes[1] = b.envelopes[0].clone(),
            5 => b.envelopes[0].payload.push(' '),
            6 => b.envelopes[0].source = "unknown".into(),
            7 => b.envelopes[0].signature_hex.replace_range(..2, "+0"),
            _ => e.events.push(e.events[0].clone()),
        }
        assert!(p.verify(&e, &b, TODAY).is_err(), "{fixture}");
    }
}

#[test]
fn dated_trust_expires_and_must_already_exist_at_issuance() {
    let (mut p, e, b) = case();
    assert!(p.verify(&e, &b, "2026-10-20").unwrap().passed);
    for day in ["2026-10-12", "2026-10-21", "2026-10-40", "2026-1-2"] {
        assert!(p.verify(&e, &b, day).is_err());
    }
    p.authorities[0].valid_through = "2026-10-13".into();
    assert!(p.verify(&e, &b, TODAY).is_err());
    p.authorities[0].valid_through = "2026-10-20".into();
    p.authorities[0].valid_from = TODAY.into();
    assert!(p.verify(&e, &b, TODAY).is_err());
}

#[test]
fn an_importer_can_prepare_a_scoped_inventory_but_cannot_approve_it() {
    let (p, e, b) = case();
    let expected = p.inventory(e.events.clone()).unwrap();
    assert!(p.verify(&expected, &b, TODAY).unwrap().passed);
    assert!(p.inventory(vec![]).is_err());
    let mut invalid = e.events;
    if let Event::Cash { posting } = &mut invalid[1] {
        posting.amount = i64::MIN;
    }
    assert!(p.inventory(invalid).is_err());
}
