//! A master agreement cited by a direct account must not silently name
//! an unrelated local account. A record for a person, legal entity or
//! external party may represent several accounts. Do not compare names.
use super::{Check, Index, Record};
use serde_json::Value;
use std::collections::HashSet;
use std::ptr;

fn same_party(left: &Value, right: &Value) -> bool {
    ptr::eq(left, right)
        || left["lei"]
            .as_str()
            .is_some_and(|lei| !lei.is_empty() && right["lei"] == lei)
}

fn parent_is_signer(account: &Value, signer: &Value, index: &Index<'_>) -> bool {
    let mut seen = HashSet::new();
    let mut next = index.target(account, "parent_vendor", "vendor");
    while let Some(parent) = next {
        if !seen.insert(parent["id"].as_str()) {
            break;
        }
        if same_party(parent, signer) {
            return true;
        }
        next = index.target(parent, "parent_vendor", "vendor");
    }
    false
}

pub(super) fn check(record: &Record<'_>, index: &Index<'_>) -> Check {
    let customer = record.slug == "customer";
    let key = if customer {
        "master_subscription_agreement"
    } else {
        "master_agreement"
    };
    let account = record.value;
    let Some(agreement) = index.target(account, key, "contract") else {
        return Ok(());
    };
    if let Some(party) = index.target(agreement, "counterparty", record.slug) {
        // Several accounts can explicitly share the signer's agreement.
        // This does not establish that each account was a signatory.
        if same_party(account, party)
            || index
                .target(party, key, "contract")
                .is_some_and(|other| ptr::eq(agreement, other))
            || (!customer && parent_is_signer(account, party, index))
        {
            return Ok(());
        }
        return Err(
            "master agreement names a different account without a shared agreement or vendor parent",
        );
    }
    // A vendor can also be a customer. Compare across directories only
    // when the vendor's declared role excludes that interpretation.
    let other = if customer { "vendor" } else { "customer" };
    if let Some(party) = index.target(agreement, "counterparty", other) {
        let vendor = if customer { party } else { account };
        if vendor["relationship"] == "vendor_only" && !same_party(account, party) {
            return Err("vendor-only master agreement cannot stand in for a customer agreement");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::issues;
    use serde_json::json;

    #[test]
    fn swapping_two_valid_account_links_is_not_a_group_agreement() {
        let mut rows = [
            (
                "customer",
                "customers/east.yaml",
                json!({
                    "id":"accounts/e", "master_subscription_agreement":"legal/a"
                }),
            ),
            (
                "customer",
                "customers/west.yaml",
                json!({
                    "id":"accounts/w", "master_subscription_agreement":"agreements/b"
                }),
            ),
            (
                "contract",
                "legal/a.yaml",
                json!({"id":"agreements/a","counterparty":"accounts/e"}),
            ),
            (
                "contract",
                "legal/b.yaml",
                json!({"id":"agreements/b","counterparty":"customers/west"}),
            ),
        ];
        assert_eq!(issues(&rows), "");
        rows[0].2["master_subscription_agreement"] = json!("legal/b");
        // Both point to the named account's master, possibly an umbrella.
        assert_eq!(issues(&rows), "");
        rows[1].2["master_subscription_agreement"] = json!("legal/a");
        assert_eq!(issues(&rows).matches("different account").count(), 2);
    }

    #[test]
    fn an_account_cannot_borrow_a_supplier_contract_or_match_on_its_label() {
        let mut rows = [
            (
                "customer",
                "customers/a.yaml",
                json!({
                    "id":"customers/a", "display_name":"Shop", "master_subscription_agreement":"legal/a"
                }),
            ),
            (
                "vendor",
                "vendors/a.yaml",
                json!({
                    "id":"vendors/a", "display_name":"Shop", "relationship":"vendor_only", "master_agreement":"legal/a"
                }),
            ),
            (
                "contract",
                "legal/a.yaml",
                json!({"id":"legal/a","counterparty":"vendors/a"}),
            ),
        ];
        assert!(issues(&rows).contains("vendor-only"));
        rows[2].2["counterparty"] = json!("customers/a");
        assert!(issues(&rows).contains("vendor-only"));
        rows[1].2["relationship"] = json!("mutual");
        assert_eq!(issues(&rows), "");
        for party in ["entity/parent", "person/contact", "partner:vendors/shop"] {
            rows[2].2["counterparty"] = json!(party);
            assert_eq!(issues(&rows), "");
        }
    }

    #[test]
    fn a_vendor_can_use_an_ancestor_agreement_without_implicit_name_matching() {
        let mut rows = [
            (
                "vendor",
                "vendors/a.yaml",
                json!({
                    "id":"vendors/a", "master_agreement":"legal/a","parent_vendor":"vendors/b"
                }),
            ),
            (
                "vendor",
                "vendors/b.yaml",
                json!({"id":"vendors/b","parent_vendor":"vendors/c"}),
            ),
            (
                "vendor",
                "vendors/c.yaml",
                json!({"id":"vendors/parent","lei":"12345678901234567890"}),
            ),
            (
                "contract",
                "legal/a.yaml",
                json!({"id":"legal/a","counterparty":"vendors/parent"}),
            ),
        ];
        assert_eq!(issues(&rows), "");
        rows[1].2["parent_vendor"] = json!("vendors/a");
        assert!(issues(&rows).contains("different account"));
        rows[0].2["lei"] = json!("12345678901234567890");
        assert_eq!(issues(&rows), "");
    }
}
