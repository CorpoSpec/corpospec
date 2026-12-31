//! Job requisition with **mandatory EU 2023/970 pay-band disclosure**
//!
//!
//! EU Pay Transparency Directive 2023/970 Art. 5 requires job postings
//! to disclose pay bands at the time of posting. Validator rule
//! L4-REQ-1 enforces `salary_disclosed_band` non-null when any
//! posted_jurisdictions[] is in the EU.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Posting location — either a fixed postal address or a remote
/// designation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PostedLocation {
    Address(PostalAddress),
    Remote { country: IsoCountry },
}

/// Salary frequency basis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SalaryFrequency {
    Annual,
    Monthly,
    Hourly,
}

/// Disclosed salary band — EU 2023/970 Art. 5 mandatory for EU
/// postings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SalaryBand {
    pub currency: IsoCurrency,
    pub low: f64,
    pub high: f64,
    pub frequency: SalaryFrequency,
    /// Free-form basis statement (e.g. `"Title-V matched against
    /// internal level 4 band"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<String>,
}

/// Equity-band (optional disclosure).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EquityBand {
    pub low_pct: f64,
    pub high_pct: f64,
    /// Pool reference basis (typically post-money fully-diluted).
    pub reference_basis: String,
    /// Reference to the option plan covering this equity band.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["option-plan"])))]
    pub option_plan_ref: Option<PathRef>,
}

/// Requisition lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RequisitionState {
    Draft,
    Open,
    OnHold,
    Closed,
    Filled,
}

/// Job requisition record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct JobRequisition {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// PathRef into `people/roles/<slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub role: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub headcount: i32,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub hiring_manager: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub recruiter: Option<PathRef>,
    /// Posting locations.
    pub posted_locations: Vec<PostedLocation>,
    /// Jurisdictions the posting is published in (drives EU 2023/970
    /// applicability).
    pub posted_jurisdictions: Vec<IsoCountry>,
    /// Mandatory when `posted_jurisdictions` contains any EU member
    /// state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salary_disclosed_band: Option<SalaryBand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equity_disclosed_band: Option<EquityBand>,
    /// References to benefit plans for this position.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["benefit-plan"])))]
    pub benefits_summary: Vec<PathRef>,
    /// External job-board / careers-page URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posting_url: Option<String>,
    pub state: RequisitionState,
    pub opened_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<IsoDate>,
    /// PathRef into a relevant BDR / decision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub bdr_reference: Option<PathRef>,
    /// PathRef into the consent-record template applied to candidates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["consent-record"])))]
    pub consent_record_template: Option<PathRef>,
}

/// ISO 3166-1 alpha-2 country codes of EU member states. Drives the
/// EU 2023/970 applicability check.
pub const EU_MEMBER_STATES: &[&str] = &[
    "AT", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "ES", "FI", "FR", "GR", "HR", "HU", "IE", "IT",
    "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK",
];

impl JobRequisition {
    /// Whether the requisition targets any EU jurisdiction.
    pub fn targets_eu(&self) -> bool {
        self.posted_jurisdictions
            .iter()
            .any(|j| EU_MEMBER_STATES.contains(&j.0.as_str()))
    }

    /// EU 2023/970 compliance check — pay-band must be disclosed when
    /// posting in any EU jurisdiction.
    pub fn satisfies_eu_2023_970(&self) -> bool {
        if !self.targets_eu() {
            return true;
        }
        self.salary_disclosed_band.is_some()
    }

    /// Whether the band low ≤ high (a degenerate band like 100k-50k is
    /// a schema bug).
    pub fn band_well_formed(&self) -> bool {
        match &self.salary_disclosed_band {
            Some(b) => b.low <= b.high,
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_req() -> JobRequisition {
        JobRequisition {
            id: PathRef("people/hiring/reqs/qa-2026".into()),
            role: PathRef("people/roles/qa".into()),
            entity: PathRef("entity/sample-entity".into()),
            headcount: 1,
            hiring_manager: PathRef("people/team/member".into()),
            recruiter: None,
            posted_locations: vec![PostedLocation::Remote {
                country: IsoCountry("DE".into()),
            }],
            posted_jurisdictions: vec![
                IsoCountry("DE".into()),
                IsoCountry("AT".into()),
                IsoCountry("CH".into()),
            ],
            salary_disclosed_band: Some(SalaryBand {
                currency: IsoCurrency("EUR".into()),
                low: 90_000.0,
                high: 130_000.0,
                frequency: SalaryFrequency::Annual,
                basis: Some("Example pay scale".into()),
            }),
            equity_disclosed_band: Some(EquityBand {
                low_pct: 0.5,
                high_pct: 1.5,
                reference_basis: "post-money fully-diluted".into(),
                option_plan_ref: Some(PathRef("entity/equity/option-plans/vsop-2026".into())),
            }),
            benefits_summary: vec![],
            posting_url: None,
            state: RequisitionState::Open,
            opened_at: IsoDate("2026-06-15".into()),
            closed_at: None,
            bdr_reference: Some(PathRef("governance/decisions/0001-sample".into())),
            consent_record_template: None,
        }
    }

    #[test]
    fn posted_location_tag_serialization() {
        let loc = PostedLocation::Remote {
            country: IsoCountry("DE".into()),
        };
        let json = serde_json::to_string(&loc).unwrap();
        assert!(json.contains("\"kind\":\"remote\""));
    }

    #[test]
    fn targets_eu_true_when_eu_member_in_list() {
        let r = sample_req();
        assert!(r.targets_eu());
    }

    #[test]
    fn targets_eu_false_when_only_non_eu() {
        let mut r = sample_req();
        r.posted_jurisdictions = vec![IsoCountry("US".into()), IsoCountry("CH".into())];
        assert!(!r.targets_eu());
    }

    #[test]
    fn satisfies_eu_2023_970_when_band_disclosed() {
        let r = sample_req();
        assert!(r.satisfies_eu_2023_970());
    }

    #[test]
    fn fails_eu_2023_970_when_band_missing_for_eu() {
        let mut r = sample_req();
        r.salary_disclosed_band = None;
        assert!(!r.satisfies_eu_2023_970());
    }

    #[test]
    fn satisfies_eu_2023_970_when_non_eu_no_band() {
        let mut r = sample_req();
        r.posted_jurisdictions = vec![IsoCountry("US".into())];
        r.salary_disclosed_band = None;
        // EU directive doesn't apply, so absence is OK.
        assert!(r.satisfies_eu_2023_970());
    }

    #[test]
    fn band_well_formed_detects_inversion() {
        let mut r = sample_req();
        r.salary_disclosed_band = Some(SalaryBand {
            currency: IsoCurrency("EUR".into()),
            low: 200_000.0,
            high: 100_000.0, // inverted
            frequency: SalaryFrequency::Annual,
            basis: None,
        });
        assert!(!r.band_well_formed());
    }

    #[test]
    fn eu_member_states_includes_27() {
        assert_eq!(EU_MEMBER_STATES.len(), 27);
    }
}
