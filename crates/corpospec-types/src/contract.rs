//! Generic commercial contract
//!
//! Distinct from employment_contract.rs (employee), DPA (Art. 28
//! processor), term_sheet (financing). Captures master agreements,
//! statements of work, NDAs, IP licences, leases, subscription
//! agreements, joint-development agreements, etc. UNIDROIT Principles
//! of International Commercial Contracts (2016) inform the term
//! taxonomy. ISO 21500 (project management) ties for SOWs.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Contract kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ContractKind {
    /// Master Services Agreement.
    Msa,
    /// Statement of Work (under an MSA).
    Sow,
    /// Non-Disclosure / Confidentiality.
    Nda,
    /// Software / IP licence (in-bound or out-bound).
    Licence,
    /// Subscription / SaaS terms.
    Subscription,
    /// Reseller / partnership / channel.
    Partnership,
    /// Joint development / collaboration.
    JointDevelopment,
    /// Loan / facility (cross-link to debt.rs).
    Loan,
    /// Lease (office, equipment).
    Lease,
    /// Asset purchase.
    AssetPurchase,
    /// Share purchase agreement.
    SharePurchaseAgreement,
    /// Convertible loan / SAFE / Wandeldarlehen.
    ConvertibleInstrument,
    /// IP assignment.
    IpAssignment,
    /// Letter of Intent / Memorandum of Understanding.
    LetterOfIntent,
    /// Settlement agreement.
    Settlement,
    /// Side letter (amends another contract).
    SideLetter,
    Other,
}

/// Party role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PartyRole {
    /// Us (the entity governed by this CorpoSpec).
    Self_,
    /// External counterparty.
    Counterparty,
    /// Multi-party contract — additional party.
    AdditionalParty,
    /// Guarantor / surety.
    Guarantor,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ContractRecordStatus {
    /// Under negotiation / drafting.
    Negotiating,
    /// Out for signature.
    AwaitingSignature,
    /// All parties signed.
    Signed,
    /// In force / executing.
    Active,
    /// Expired (term elapsed).
    Expired,
    /// Terminated for cause / convenience.
    Terminated,
    /// Superseded by another contract.
    Superseded,
}

/// Renewal behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RenewalMode {
    /// No renewal — terminates at end.
    Manual,
    /// Auto-renew unless opted out.
    Evergreen,
    /// Auto-renew for a fixed extension.
    FixedExtension,
    /// Mutual written agreement only.
    MutualWrittenOnly,
}

/// One party.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ContractParty {
    /// PathRef to entity / person (entity for B2B, person for
    /// individual counterparties).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub party_ref: PathRef,
    pub role: PartyRole,
    /// Legal name (for the executed-document of-record).
    pub legal_name: String,
    pub jurisdiction: IsoCountry,
    /// PathRef to authorised signatory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub signatory: Option<PathRef>,
    /// Date the party signed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_on: Option<IsoDate>,
}

/// Generic commercial contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ContractRecord {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub kind: ContractKind,
    pub status: ContractRecordStatus,
    pub title: String,
    pub parties: Vec<ContractParty>,
    pub effective_from: IsoDate,
    /// Term end (None = perpetual / evergreen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
    pub renewal_mode: RenewalMode,
    /// Fixed-extension period if applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renewal_term: Option<String>,
    /// Termination notice required (ISO 8601 duration).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub termination_notice: Option<String>,
    /// Governing law (e.g. "Laws of the Federal Republic of Germany").
    pub governing_law: String,
    /// Forum / venue (e.g. "Courts of Berlin", "ICC arbitration").
    pub forum: String,
    /// Contract value currency + amount (annual or one-off — context-
    /// dependent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_currency: Option<IsoCurrency>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_amount: Option<f64>,
    /// PathRef to executed document.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub document_ref: PathRef,
    /// PathRef to template used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub template_ref: Option<PathRef>,
    /// PathRefs to predecessor contracts (if this one supersedes them).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub supersedes: Vec<PathRef>,
    /// PathRefs to side letters / amendments.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub amendments: Vec<PathRef>,
    /// Renewal-review owner.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub renewal_owner: PathRef,
    /// Days-before-expiry to start renewal review.
    pub renewal_review_lead_days: i32,
    /// Computed renewal-review trigger date.
    pub renewal_review_due: IsoDate,
    /// Retention 10y after termination (HGB §257 / equivalent).
    pub retention_until: IsoDate,
    pub confidentiality: Confidentiality,
}

impl ContractRecord {
    /// Whether the contract is currently in force.
    pub fn is_in_force(&self, today: &IsoDate) -> bool {
        if !matches!(
            self.status,
            ContractRecordStatus::Active | ContractRecordStatus::Signed
        ) {
            return false;
        }
        if today.0.as_str() < self.effective_from.0.as_str() {
            return false;
        }
        if let Some(end) = &self.effective_to
            && today.0.as_str() > end.0.as_str()
        {
            return false;
        }
        true
    }

    /// Whether all parties have signed.
    pub fn fully_executed(&self) -> bool {
        self.parties.iter().all(|p| p.signed_on.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_contract() -> ContractRecord {
        ContractRecord {
            id: PathRef("legal/contracts/sample-msa-2026".into()),
            kind: ContractKind::Msa,
            status: ContractRecordStatus::Active,
            title: "Master Services Agreement — Sample GmbH".into(),
            parties: vec![
                ContractParty {
                    party_ref: PathRef("entity/sample-entity".into()),
                    role: PartyRole::Self_,
                    legal_name: "Example UG (haftungsbeschränkt)".into(),
                    jurisdiction: IsoCountry("DE".into()),
                    signatory: Some(PathRef("people/team/member".into())),
                    signed_on: Some(IsoDate("2026-03-15".into())),
                },
                ContractParty {
                    party_ref: PathRef("market/customers/sample-gmbh".into()),
                    role: PartyRole::Counterparty,
                    legal_name: "Sample Gesellschaft mit beschränkter Haftung".into(),
                    jurisdiction: IsoCountry("DE".into()),
                    signatory: Some(PathRef("people/external/sample-cfo".into())),
                    signed_on: Some(IsoDate("2026-03-15".into())),
                },
            ],
            effective_from: IsoDate("2026-04-01".into()),
            effective_to: Some(IsoDate("2027-03-31".into())),
            renewal_mode: RenewalMode::Evergreen,
            renewal_term: Some("P1Y".into()),
            termination_notice: Some("P60D".into()),
            governing_law: "Laws of the Federal Republic of Germany".into(),
            forum: "Courts of Berlin".into(),
            value_currency: Some(IsoCurrency("EUR".into())),
            value_amount: Some(14_400.0),
            document_ref: PathRef("legal/contracts/signed/sample-msa-2026.pdf".into()),
            template_ref: Some(PathRef("legal/templates/msa-annual-2026".into())),
            supersedes: vec![],
            amendments: vec![],
            renewal_owner: PathRef("people/team/cs-manager".into()),
            renewal_review_lead_days: 90,
            renewal_review_due: IsoDate("2026-12-31".into()),
            retention_until: IsoDate("2037-03-31".into()),
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn is_in_force_within_window() {
        let c = sample_contract();
        assert!(c.is_in_force(&IsoDate("2026-06-01".into())));
    }

    #[test]
    fn is_in_force_false_after_end() {
        let c = sample_contract();
        assert!(!c.is_in_force(&IsoDate("2027-05-01".into())));
    }

    #[test]
    fn fully_executed_true_when_all_signed() {
        let c = sample_contract();
        assert!(c.fully_executed());
    }

    #[test]
    fn fully_executed_false_when_pending() {
        let mut c = sample_contract();
        c.parties[1].signed_on = None;
        assert!(!c.fully_executed());
    }
}
