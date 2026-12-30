//! Customer records for commercial relationships, separate from creator and vendor ledgers.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Customer kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CustomerKind {
    /// Business-to-business (legal entity counterparty).
    B2b,
    /// Business-to-consumer (natural person counterparty).
    B2c,
    /// Creator collaborator (BDR 0054).
    CreatorCollaborator,
    /// Internal / dogfooding tenant.
    InternalTenant,
    /// Government / public sector.
    PublicSector,
    /// Educational institution.
    Education,
    /// Non-profit / NGO.
    NonProfit,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CustomerStatus {
    Trial,
    Active,
    Paused,
    /// Voluntary cancellation.
    Churned,
    /// Involuntary cancellation (non-payment, ToS).
    Terminated,
    Archived,
}

/// Tier (segmentation / pricing band).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CustomerTier {
    Starter,
    Growth,
    /// Strategic enterprise / mid-market.
    Business,
    Enterprise,
    /// Strategic logo (lighthouse account).
    Strategic,
}

/// Billing identifier (tax / VAT).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TaxIdentifier {
    /// Identifier kind (e.g. "vat_id", "ein", "ust_id", "abn").
    pub kind: String,
    pub value: String,
    pub issuing_country: IsoCountry,
}

/// Customer master record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Customer {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub kind: CustomerKind,
    pub tier: CustomerTier,
    pub status: CustomerStatus,
    /// Legal name (B2B) OR pseudonymised reference (B2C).
    pub display_name: String,
    /// Legal name (always present for B2B; None for B2C to honour
    /// data minimisation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_name: Option<String>,
    pub jurisdiction: IsoCountry,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tax_ids: Vec<TaxIdentifier>,
    /// LEI per ISO 17442 (B2B).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lei: Option<Lei>,
    /// Billing address.
    pub billing_address: PostalAddress,
    /// Tax address (often equal to billing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_address: Option<PostalAddress>,
    /// Subscription / pricing plan reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["pricing-plan"])))]
    pub pricing_plan_ref: Option<PathRef>,
    /// Monthly recurring revenue (in plan currency).
    pub mrr_currency: IsoCurrency,
    pub mrr_amount: f64,
    /// Annual contract value (None for month-to-month).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acv_amount: Option<f64>,
    /// PathRef to active master subscription agreement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub master_subscription_agreement: Option<PathRef>,
    /// PathRef to the DPA we entered into as processor for this
    /// customer's data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["dpa"])))]
    pub customer_dpa_ref: Option<PathRef>,
    /// Account-owner (PathRef to people/team/...).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub account_owner: PathRef,
    /// Customer-success owner (None ⇒ same as account_owner).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub success_owner: Option<PathRef>,
    pub onboarded_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub churned_at: Option<IsoDate>,
    /// PII class for this record (B2C usually Personal; B2B Internal).
    pub pii_class: PiiClass,
}

impl Customer {
    /// Whether actively generating revenue.
    pub fn is_active(&self) -> bool {
        matches!(self.status, CustomerStatus::Active | CustomerStatus::Trial)
    }

    /// Annualised MRR (12 × MRR), or ACV when explicitly set.
    pub fn annualised_revenue(&self) -> f64 {
        self.acv_amount.unwrap_or(self.mrr_amount * 12.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_customer() -> Customer {
        Customer {
            id: PathRef("market/customers/sample-gmbh".into()),
            kind: CustomerKind::B2b,
            tier: CustomerTier::Business,
            status: CustomerStatus::Active,
            display_name: "Sample GmbH".into(),
            legal_name: Some("Sample Gesellschaft mit beschränkter Haftung".into()),
            jurisdiction: IsoCountry("DE".into()),
            tax_ids: vec![TaxIdentifier {
                kind: "vat_id".into(),
                value: "DE123456789".into(),
                issuing_country: IsoCountry("DE".into()),
            }],
            lei: None,
            billing_address: PostalAddress {
                street: Some("Musterstr. 1".into()),
                postal_code: Some("10115".into()),
                city: Some("Berlin".into()),
                state: None,
                country: IsoCountry("DE".into()),
            },
            tax_address: None,
            pricing_plan_ref: Some(PathRef("product/plans/annual-2026".into())),
            mrr_currency: IsoCurrency("EUR".into()),
            mrr_amount: 1_200.0,
            acv_amount: Some(14_400.0),
            master_subscription_agreement: Some(PathRef("legal/contracts/sample-msa-2026".into())),
            customer_dpa_ref: Some(PathRef("legal/contracts/dpas/sample-2026".into())),
            account_owner: PathRef("people/team/sales-rep".into()),
            success_owner: Some(PathRef("people/team/cs-manager".into())),
            onboarded_at: IsoDate("2026-03-15".into()),
            churned_at: None,
            pii_class: PiiClass::Internal,
        }
    }

    #[test]
    fn is_active_true_when_active() {
        let c = sample_customer();
        assert!(c.is_active());
    }

    #[test]
    fn annualised_revenue_uses_acv() {
        let c = sample_customer();
        assert!((c.annualised_revenue() - 14_400.0).abs() < 1e-9);
    }

    #[test]
    fn annualised_revenue_falls_back_to_mrr_x12() {
        let mut c = sample_customer();
        c.acv_amount = None;
        assert!((c.annualised_revenue() - 14_400.0).abs() < 1e-9);
    }
}
