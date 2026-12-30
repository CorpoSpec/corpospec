//! Regulatory filing register
//!
//! Tracks every filing with a registry or authority: company-register
//! filings (DE Handelsregister, UK Companies House, US Secretary of
//! State, FR RCS, NL KVK); securities registries (BaFin, FCA, SEC,
//! CSSF); financial-crime registers (US FinCEN BOI per Corporate
//! Transparency Act, DE Transparenzregister per GwG §20, FR
//! RBE); supervisory filings (annual accounts under HGB §325 / UK
//! sections 441–442 / SEC 10-K + 10-Q).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Registry / authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Registry {
    /// DE Handelsregister (Amtsgericht commercial register).
    DeHandelsregister,
    /// DE Transparenzregister (GwG §20 — UBO).
    DeTransparenzregister,
    /// DE Unternehmensregister (annual accounts).
    DeUnternehmensregister,
    /// DE Finanzamt.
    DeFinanzamt,
    /// DE BaFin (financial supervisory).
    DeBaFin,
    /// UK Companies House.
    UkCompaniesHouse,
    /// UK HMRC.
    UkHmrc,
    /// UK FCA.
    UkFca,
    /// US Secretary of State.
    UsSecOfState,
    /// US IRS.
    UsIrs,
    /// US FinCEN (BOI under CTA).
    UsFincen,
    /// US Securities and Exchange Commission.
    UsSec,
    /// US State Tax Authority.
    UsStateTaxAuthority,
    /// FR Registre du Commerce et des Sociétés.
    FrRcs,
    /// FR INPI Registre des Bénéficiaires Effectifs.
    FrRbe,
    /// NL Kamer van Koophandel.
    NlKvk,
    /// AT Firmenbuch.
    AtFirmenbuch,
    /// CH Handelsregister (Zefix).
    ChHandelsregister,
    /// EU Trademark Office (EUIPO).
    EuEuipo,
    /// World IP Organization.
    Wipo,
    /// EU Data Protection Authorities portal.
    EuDpa,
    /// LkSG BAFA (Bundesamt für Wirtschaft und Ausfuhrkontrolle).
    DeBafa,
    Other,
}

/// Filing kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FilingKind {
    /// Incorporation / formation.
    Incorporation,
    /// Amendment to articles / charter / partnership agreement.
    Amendment,
    /// Director / officer change.
    DirectorChange,
    /// Shareholder list (Gesellschafterliste §40 GmbHG).
    ShareholderList,
    /// Annual confirmation / return.
    AnnualReturn,
    /// Annual accounts / financial statements.
    AnnualAccounts,
    /// Tax return (corporate income).
    TaxReturn,
    /// VAT return.
    VatReturn,
    /// Beneficial-ownership report (UBO/BOI).
    BeneficialOwnership,
    /// Merger / acquisition.
    MaTransaction,
    /// Dissolution / liquidation.
    Dissolution,
    /// Significant-shareholding notification (Stimmrechtsmitteilung).
    ShareholderNotification,
    /// Insider-trading notification (DG, BaFin).
    InsiderTrading,
    /// Trademark / patent filing.
    IpRegistration,
    /// LkSG annual report.
    LksgAnnualReport,
    /// CSRD sustainability report.
    CsrdReport,
    Other,
}

/// Filing lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FilingStatus {
    Draft,
    Submitted,
    Acknowledged,
    Approved,
    Rejected,
    Withdrawn,
    AmendmentRequested,
    /// Late (filed after statutory deadline).
    Late,
}

/// Regulatory filing record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RegulatoryFiling {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub registry: Registry,
    pub jurisdiction: IsoCountry,
    pub kind: FilingKind,
    pub status: FilingStatus,
    /// Registry's accession / file number after acknowledgement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accession_number: Option<String>,
    pub filed_on: IsoDate,
    /// Effective date (often filed_on, sometimes future-dated).
    pub effective_on: IsoDate,
    /// Statutory deadline this filing was made against.
    pub statutory_deadline: IsoDate,
    /// PathRef to the filed artefact.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub artefact_ref: PathRef,
    /// PathRef to the acknowledgement / receipt from the registry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub acknowledgement_ref: Option<PathRef>,
    /// Filing fee paid (in currency of jurisdiction).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee_currency: Option<IsoCurrency>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee_amount: Option<f64>,
    /// PathRef to legal counsel who advised on the filing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor"])))]
    pub counsel_ref: Option<PathRef>,
    /// Owner / responsible party internal to the company.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// Retention until 10 years (HGB §257 / equivalent).
    pub retention_until: IsoDate,
}

impl RegulatoryFiling {
    /// Whether the filing was made on or before its statutory
    /// deadline.
    pub fn filed_on_time(&self) -> bool {
        self.filed_on.0.as_str() <= self.statutory_deadline.0.as_str()
    }

    /// Whether the filing has been acknowledged by the registry.
    pub fn is_acknowledged(&self) -> bool {
        matches!(
            self.status,
            FilingStatus::Acknowledged | FilingStatus::Approved
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_filing() -> RegulatoryFiling {
        RegulatoryFiling {
            id: PathRef("legal/filings/de-hrb-2026-amendment".into()),
            entity: PathRef("entity/sample-entity".into()),
            registry: Registry::DeHandelsregister,
            jurisdiction: IsoCountry("DE".into()),
            kind: FilingKind::DirectorChange,
            status: FilingStatus::Approved,
            accession_number: Some("HRB 765497 — Eintragung 03".into()),
            filed_on: IsoDate("2026-05-15".into()),
            effective_on: IsoDate("2026-06-01".into()),
            statutory_deadline: IsoDate("2026-06-15".into()),
            artefact_ref: PathRef("legal/filings/artefacts/de-hrb-2026-amendment.pdf".into()),
            acknowledgement_ref: Some(PathRef(
                "legal/filings/acks/de-hrb-2026-amendment.pdf".into(),
            )),
            fee_currency: Some(IsoCurrency("EUR".into())),
            fee_amount: Some(150.0),
            counsel_ref: Some(PathRef("vendors/lawyers/example-rae".into())),
            owner: PathRef("people/team/general-counsel".into()),
            retention_until: IsoDate("2036-06-01".into()),
        }
    }

    #[test]
    fn filed_on_time_true() {
        let f = sample_filing();
        assert!(f.filed_on_time());
    }

    #[test]
    fn filed_on_time_false_when_late() {
        let mut f = sample_filing();
        f.filed_on = IsoDate("2026-07-01".into());
        assert!(!f.filed_on_time());
    }

    #[test]
    fn is_acknowledged_true_when_approved() {
        let f = sample_filing();
        assert!(f.is_acknowledged());
    }
}
