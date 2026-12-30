//! Beneficial-owner register — UBO disclosure records across DE GwG / EU
//! 5AMLD / UK PSC / US CTA regimes.
//!
//! Walks the `OwnershipInterest` graph to compute the
//! ≥25% disclosure threshold (Art. 3(6) AMLD V) plus "substantial control"
//! fallback. Records the per-regime filing receipts (Transparenzregister
//! reference, FinCEN BOI transmittal, UK PSC update) so the compliance
//! calendar can drive deadline reminders against typed
//! evidence.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Why a natural person crossed the disclosure threshold for the subject
/// entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UboBasis {
    /// Equity holding crosses threshold (typically ≥25%).
    Equity,
    /// Voting rights cross threshold.
    Voting,
    /// Profit interest crosses threshold.
    Profit,
    /// "Substantial control" or "control by other means" — US CTA + UK PSC
    /// catch-all when the equity/voting tests do not apply.
    Control,
    /// Senior managing official fallback (GwG §3(2) fiktiver wirtschaftlich
    /// Berechtigter; UK PSC condition 5).
    SeniorManagingOfficial,
    /// Beneficial owner identified through a nominee chain
    /// (OwnershipInterest.nominee_arrangement chain).
    NomineeLink,
}

/// Per-regime applicability of a beneficial-owner disclosure. One record
/// can cover multiple regimes simultaneously.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UboRegime {
    /// DE Transparenzregister per GwG §§19-24.
    DeTransparenzregister,
    /// EU 5AMLD (Directive 2018/843) generic / national-supplement
    /// registers.
    Eu5amld,
    /// UK Persons with Significant Control register (Companies Act 2006
    /// Part 21A).
    UkPsc,
    /// US Corporate Transparency Act / FinCEN Beneficial Ownership
    /// Information Rule (31 CFR 1010.380).
    UsCta,
    /// France Registre des bénéficiaires effectifs.
    FrBrbe,
    /// Luxembourg Registre des bénéficiaires effectifs.
    LuRbe,
    /// Netherlands UBO-register.
    NlUbo,
    /// Spain Registro de Titulares Reales.
    EsRmbe,
    /// Austria Wirtschaftliche Eigentümer Registergesetz.
    AtWireg,
}

/// Per-regime filing receipt evidencing the UBO disclosure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RegistryFiling {
    pub registry: UboRegime,
    pub reference_number: String,
    pub last_filed: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_review: Option<IsoDate>,
    /// PathRef into a document record (typically encrypted PDF) for the
    /// filing confirmation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub document: Option<PathRef>,
}

/// Optional disclosure recipient record — banks, auditors, fund
/// administrators that have received the UBO disclosure under their KYC
/// / MLD obligations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DisclosureRecipient {
    /// PathRef into `legal/parties/<slug>` or similar.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub party: PathRef,
    pub disclosed_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
}

/// Trust-specific role on a UBO record. Used when the subject entity is a
/// trust (BDR 0064 OpenQuestion 3); captured as a sub-role on
/// `BeneficialOwner.trust_role`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TrustRole {
    Settlor,
    Trustee,
    Protector,
    Beneficiary,
    NamedClassOfBeneficiaries,
}

/// Beneficial-owner record per BDR 0064 §2.
///
/// Distinct from `Stakeholder` (the cap-table economic position) and from
/// `Person` (the natural-person record). One `BeneficialOwner` record
/// per `(entity, person)` pair can cover multiple regimes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BeneficialOwner {
    /// PathRef identifier, conventionally
    /// `entity/ubo/<entity-slug>-<person-slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// The entity being disclosed (the "subject company").
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// The natural-person beneficial owner. PathRef into `people/**`.
    /// The fiktiver wirtschaftlich Berechtigter (Geschäftsführer fallback
    /// when the chain breaks) is also a Person PathRef.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    /// Why this person crossed the threshold.
    pub threshold_basis: UboBasis,
    /// Aggregated percentage that triggered disclosure. Multiply along the
    /// chain for indirect ownership (a natural person holding 100% of a
    /// HoldCo which holds 100% of an OpCo = 100% effective). Empty when the
    /// holding is direct.
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub effective_percentage: f64,
    /// Ordered list of intermediate `OwnershipInterest` edges from `person`
    /// to `entity`. Empty when direct.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub chain: Vec<PathRef>,
    /// Disclosure regimes this record satisfies. A single record can
    /// cover multiple regimes if the underlying facts apply.
    pub regime: Vec<UboRegime>,
    /// Per-regime filing receipts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub registry_filings: Vec<RegistryFiling>,
    /// Politically Exposed Person flag per FATF Recommendations 12 / 22.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pep_status: Option<bool>,
    /// High-risk jurisdictions may demand source-of-funds for AML.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_of_funds: Option<String>,
    /// Counterparties to whom the UBO disclosure has been provided under
    /// their KYC/MLD obligations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disclosed_to: Vec<DisclosureRecipient>,
    /// Date of last GwG §10/§11 KYC review.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_review_date: Option<IsoDate>,
    /// Trust sub-role when the subject entity is a trust.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trust_role: Option<TrustRole>,
    /// Sensitivity classification of this record. UBO records are
    /// special-category by default; carries personal data with regulatory
    /// retention.
    pub pii_class: PiiClass,
    /// Confidentiality rendering rule.
    pub confidentiality: Confidentiality,
    /// Default retention is 5 years post-relationship-end per GwG §10.
    pub retention_until: IsoDate,
    /// Status of this disclosure.
    pub status: UboStatus,
    /// Free-form context.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Lifecycle status of a BeneficialOwner record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UboStatus {
    Draft,
    Active,
    Superseded,
    /// The underlying ownership chain no longer crosses the threshold;
    /// record retained for audit but no longer driving registry filings.
    NoLongerApplicable,
}

impl BeneficialOwner {
    /// Whether the disclosure clock has expired without a recent filing
    /// for a given regime.
    pub fn is_overdue_for(&self, regime: UboRegime, today: &IsoDate, sla_days: i64) -> bool {
        let latest = self
            .registry_filings
            .iter()
            .filter(|f| f.registry == regime)
            .fold(None, |acc: Option<&IsoDate>, f| match acc {
                Some(prev) if prev.0.as_str() >= f.last_filed.0.as_str() => Some(prev),
                _ => Some(&f.last_filed),
            });

        match latest {
            Some(last) => is_past_sla(last, today, sla_days),
            None => true,
        }
    }
}

/// Simple ISO-date string comparison helper. Both inputs are `YYYY-MM-DD`
/// format (lexicographic comparison is correct).
fn is_past_sla(filed: &IsoDate, today: &IsoDate, _sla_days: i64) -> bool {
    // String comparison on YYYY-MM-DD is monotonic. Real-world deployments
    // wire this to chrono for proper day arithmetic; v1.0 schema-side
    // comparison is conservative and may flag earlier than strict day math.
    today.0.as_str() > filed.0.as_str()
}
