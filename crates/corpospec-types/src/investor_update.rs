//! Investor update.
//!
//! Captures the cadenced (monthly / quarterly) board + investor
//! report. Format follows the SaaS-investor convention popularised by
//! Jason Lemkin / Bessemer SaaSholic / a16z metrics: highlights /
//! lowlights / asks plus a KPI block (MRR/ARR/burn/runway/key hires).
//! Used for SOC 2 CC2.2 (communication of objectives) and feeds the
//! cap_table.rs board-control disclosures.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Update cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UpdateCadence {
    Monthly,
    Quarterly,
    Annual,
    AdHoc,
}

/// Audience scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UpdateAudience {
    /// Internal-only (founders + leadership).
    Internal,
    /// Board of directors.
    Board,
    /// All investors (board + non-board).
    AllInvestors,
    /// Selected lead investor only.
    LeadInvestor,
    /// Public / press.
    Public,
}

/// Standard SaaS KPI snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct KpiSnapshot {
    pub currency: IsoCurrency,
    pub mrr: f64,
    pub arr: f64,
    /// Net new MRR this period.
    pub net_new_mrr: f64,
    /// Logo count (paying customers).
    pub paying_customers: i32,
    /// Net revenue retention pct (≥100 = expansion-positive).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nrr_pct: Option<f64>,
    /// Gross revenue retention pct.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grr_pct: Option<f64>,
    /// Monthly burn (negative net cash burn = positive cash).
    pub monthly_burn: f64,
    /// Runway in months (from latest cash position).
    pub runway_months: f64,
    /// Cash on hand at period end.
    pub cash_on_hand: f64,
    /// Headcount (FTE) at period end.
    pub headcount_fte: i32,
}

/// Key event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct UpdateEvent {
    /// Short title (e.g. "Hired Director of Sales").
    pub title: String,
    /// Free-form description.
    pub description: String,
    /// PathRef to related artefact (hire BDR, BDR, opportunity).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr", "opportunity"])))]
    pub ref_path: Option<PathRef>,
}

/// Investor-update record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InvestorUpdate {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub cadence: UpdateCadence,
    pub audience: UpdateAudience,
    pub period_start: IsoDate,
    pub period_end: IsoDate,
    /// One-paragraph executive summary.
    pub summary: String,
    pub highlights: Vec<UpdateEvent>,
    pub lowlights: Vec<UpdateEvent>,
    /// Asks (what we need from the audience).
    pub asks: Vec<String>,
    pub kpis: KpiSnapshot,
    /// Key hires + departures this period.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub key_hires: Vec<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub key_departures: Vec<PathRef>,
    /// PathRefs to OKRs progressed this period.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["okr"])))]
    pub okr_refs: Vec<PathRef>,
    /// PathRefs to BDRs ratified this period.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub bdr_refs: Vec<PathRef>,
    /// PathRef to the published artefact (PDF / Notion link).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub artefact_ref: Option<PathRef>,
    pub sent_at: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub author: PathRef,
    pub confidentiality: Confidentiality,
}

impl InvestorUpdate {
    /// Burn multiple (1 ÷ ratio of net new ARR to burn). Lower is
    /// better. Bessemer convention: ≤1.0 = great, 1-2 = good, >2 =
    /// concerning.
    pub fn burn_multiple(&self) -> Option<f64> {
        let net_new_arr = self.kpis.net_new_mrr * 12.0;
        if net_new_arr == 0.0 {
            return None;
        }
        Some(self.kpis.monthly_burn / net_new_arr.max(1.0))
    }

    /// Whether runway is below the 12-month "raise now" threshold.
    pub fn needs_to_raise_soon(&self) -> bool {
        self.kpis.runway_months < 12.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_update() -> InvestorUpdate {
        InvestorUpdate {
            id: PathRef("ir/updates/2026-05".into()),
            entity: PathRef("entity/sample-entity".into()),
            cadence: UpdateCadence::Monthly,
            audience: UpdateAudience::Board,
            period_start: IsoDate("2026-05-01".into()),
            period_end: IsoDate("2026-05-31".into()),
            summary: "In May we tested the new catalog and revised our schedule.".into(),
            highlights: vec![UpdateEvent {
                title: "Completed the catalog trial".into(),
                description: "The team reviewed the plan and agreed on the next release.".into(),
                ref_path: Some(PathRef("governance/decisions/0001-sample".into())),
            }],
            lowlights: vec![UpdateEvent {
                title: "Delayed launch".into(),
                description: "The team needs another month to review the product labels.".into(),
                ref_path: None,
            }],
            asks: vec![
                "Introductions to local suppliers".into(),
                "Comments on the catalog".into(),
            ],
            kpis: KpiSnapshot {
                currency: IsoCurrency("EUR".into()),
                mrr: 22_000.0,
                arr: 264_000.0,
                net_new_mrr: 0.0,
                paying_customers: 14,
                nrr_pct: Some(108.0),
                grr_pct: Some(92.0),
                monthly_burn: 32_000.0,
                runway_months: 18.0,
                cash_on_hand: 580_000.0,
                headcount_fte: 4,
            },
            key_hires: vec![],
            key_departures: vec![],
            okr_refs: vec![PathRef("metrics/okrs/2026-q2-sample-release".into())],
            bdr_refs: vec![PathRef("governance/decisions/0001-sample".into())],
            artefact_ref: Some(PathRef("ir/updates/2026-05.pdf".into())),
            sent_at: IsoDate("2026-06-05".into()),
            author: PathRef("people/team/member".into()),
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn burn_multiple_none_when_no_growth() {
        let u = sample_update();
        // net_new_mrr = 0 ⇒ no ARR growth ⇒ undefined burn-multiple.
        assert!(u.burn_multiple().is_none());
    }

    #[test]
    fn burn_multiple_computes_with_growth() {
        let mut u = sample_update();
        u.kpis.net_new_mrr = 4_000.0; // 48k ARR added
        // burn_multiple = 32k / 48k = 0.667
        let bm = u.burn_multiple().unwrap();
        assert!((bm - (32_000.0 / 48_000.0)).abs() < 1e-9);
    }

    #[test]
    fn needs_to_raise_soon_false_at_18m() {
        let u = sample_update();
        assert!(!u.needs_to_raise_soon());
    }

    #[test]
    fn needs_to_raise_soon_true_below_12m() {
        let mut u = sample_update();
        u.kpis.runway_months = 9.0;
        assert!(u.needs_to_raise_soon());
    }
}
