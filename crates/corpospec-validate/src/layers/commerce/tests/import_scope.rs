//! A receipt describes one entity's import of events already observable at finish.
use super::{Check, Index, Record, Value, check_run, json};

const OWNER: &str = "import target belongs to another entity";
const EARLY: &str = "import precedes its source event";
const END: &str = "2026-02-28";

// Use different file stems and IDs for the issuer, account and channel. The
// receipt names the imported record by path. A manifest would name its ID.
fn receipt(slug: &str, mut target: Value, owner: &str) -> Vec<String> {
    let binding = json!({
        "id":"integrations/bindings/batch", "entity":"entity/company",
        "direction":"import", "target_schema":slug
    });
    let run = json!({
        "id":"integrations/runs/import", "binding":"integrations/bindings/batch",
        "entity":"entity/issuer", "started_on":"2026-02-27", "finished_on":END,
        "outcome":"succeeded", "rows":1, "rejected":0, "records":["records/row"]
    });
    target["id"] = json!("records/actual");
    let entries = [
        (
            "entity",
            "entity/company.yaml",
            json!({"id":"entity/issuer"}),
        ),
        (
            "entity",
            "entity/company-other.yaml",
            json!({"id":"entity/other"}),
        ),
        (
            "integration-binding",
            "integrations/bindings/batch.yaml",
            binding,
        ),
        (
            "bank-account",
            "financials/bank-accounts/main.yaml",
            json!({"id":"financials/bank-accounts/register", "entity":owner}),
        ),
        (
            "channel",
            "creator/channels/main.yaml",
            json!({
                "id":"creator/channels/other-name", "entity_id":owner,
                "published_at":"2026-03-01T00:30:00+02:00", "first_synced_at":END,
                "provenance":{"synced_at":"2026-03-05T00:00:00Z"}
            }),
        ),
        (slug, "records/row.yaml", target),
    ];
    let records = entries
        .each_ref()
        .map(|(slug, path, value)| Record { slug, path, value });
    let mut errors = Vec::new();
    check_run(
        &run,
        &Index::new(&records),
        &mut Check {
            path: "integrations/runs/import.yaml",
            errors: &mut errors,
        },
    );
    errors
}

fn expect(slug: &str, target: &Value, owner: &str, problem: Option<&str>) {
    let errors = receipt(slug, target.clone(), owner);
    if let Some(reason) = problem {
        assert!(
            errors.iter().any(|e| e.contains(reason)),
            "{slug} {target} {owner}: {errors:?}"
        );
    } else {
        assert!(errors.is_empty(), "{slug} {target} {owner}: {errors:?}");
    }
}

#[test]
fn import_scope_resolves_indirect_owners_by_id_and_path() {
    for account in [
        "financials/bank-accounts/main",
        "financials/bank-accounts/register",
    ] {
        let row = json!({"bank_account":account, "booking_date":END, "value_date":"2026-03-03"});
        expect("bank-transaction", &row, "entity/company", None);
        expect("bank-transaction", &row, "entity/other", Some(OWNER));
        expect("bank-transaction", &row, "entity/missing", Some(OWNER));
    }
    for channel in ["creator/channels/main", "creator/channels/other-name"] {
        let row = json!({"channel":channel, "date":END, "provenance":{"synced_at":"2026-03-01T04:30:00Z"}});
        expect("audience-snapshot", &row, "entity/company", None);
        expect(
            "audience-snapshot",
            &row,
            "entity/company-other",
            Some(OWNER),
        );
        expect("audience-snapshot", &row, "entity/missing", Some(OWNER));
    }
}

#[test]
fn import_scope_requires_the_issuer_even_when_the_event_date_matches() {
    let mut invoice = json!({"entity":"entity/company", "issued_at":END});
    expect("invoice-issued", &invoice, "entity/issuer", None);
    for wrong in ["entity/other", "entity/company-other", "entity/missing"] {
        invoice["entity"] = json!(wrong);
        expect("invoice-issued", &invoice, "entity/issuer", Some(OWNER));
    }
}

#[test]
fn import_scope_requires_the_event_by_finish_without_backdating_later_updates() {
    for (slug, field, mut row) in [
        (
            "trade-order",
            "ordered_on",
            json!({"entity":"entity/company", "due_on":"2026-03-10"}),
        ),
        (
            "execution",
            "completed_on",
            json!({"entity":"entity/company", "started_on":"2026-02-20"}),
        ),
        ("stock-movement", "date", json!({"entity":"entity/company"})),
        (
            "invoice-issued",
            "issued_at",
            json!({"entity":"entity/company", "due_at":"2026-03-10"}),
        ),
        (
            "invoice-received",
            "received_at",
            json!({"entity":"entity/company", "due_at":"2026-03-10"}),
        ),
        (
            "bank-transaction",
            "booking_date",
            json!({"bank_account":"financials/bank-accounts/main", "value_date":"2026-02-25"}),
        ),
        (
            "metric-observation",
            "end",
            json!({
                "entity":"entity/company", "start":"2026-02-01", "recorded_on":"2026-03-05",
                "evidence":["integrations/runs/import"]
            }),
        ),
        (
            "channel",
            "first_synced_at",
            json!({
                "entity_id":"entity/company", "published_at":"2026-02-20T23:30:00Z",
                "provenance":{"synced_at":"2026-03-05T04:00:00Z"}
            }),
        ),
        (
            "audience-snapshot",
            "date",
            json!({
                "channel":"creator/channels/main", "provenance":{"synced_at":"2026-03-05T04:00:00Z"}
            }),
        ),
    ] {
        row[field] = json!(END);
        expect(slug, &row, "entity/issuer", None);
        for invalid in [json!("2026-03-01"), json!("2026-02-29"), Value::Null] {
            row[field] = invalid;
            expect(slug, &row, "entity/issuer", Some(EARLY));
        }
    }
}

#[test]
fn import_scope_normalizes_publication_to_utc_before_comparing_days() {
    let mut channel = json!({
        "entity_id":"entity/company", "first_synced_at":END, "published_at":"2026-03-01T00:30:00+02:00",
        "provenance":{"synced_at":"2026-03-05T04:00:00Z"}
    });
    expect("channel", &channel, "entity/issuer", None);
    channel["published_at"] = json!("2026-02-28T23:30:00-02:00");
    expect("channel", &channel, "entity/issuer", Some(EARLY));
    channel["published_at"] = json!("2026-02-28T23:30:00");
    expect("channel", &channel, "entity/issuer", Some(EARLY));

    // The channel was published on February 28 UTC. Earlier audience
    // activity cannot be evidence for it even if the import came later.
    let row = json!({"channel":"creator/channels/main", "date":"2026-02-27",
        "provenance":{"synced_at":"2026-02-28T23:55:00Z"}});
    expect("audience-snapshot", &row, "entity/issuer", Some(EARLY));
}
