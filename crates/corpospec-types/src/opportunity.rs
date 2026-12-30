//! Sales-pipeline opportunity
//!
//! Captures pre-revenue commercial conversations against a customer or
//! prospect. Stages map to MEDDPICC discipline (qualified
//! decision-makers, economic buyer, decision criteria, decision
//! process, paper process, identify pain, champion, competition).
//! Probability × amount produces weighted pipeline used in financial
//! forecasting (cash_forecast.rs).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Pipeline stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OpportunityStage {
    /// Lead / inbound, not yet qualified.
    Lead,
    /// Initial qualification (BANT / MEDDPICC opening).
    Qualifying,
    /// Discovery — pain + decision process mapped.
    Discovery,
    /// Demo / evaluation.
    Demo,
    /// Proposal / commercial terms shared.
    Proposal,
    /// Active negotiation / paper process.
    Negotiation,
    /// Verbal / commit.
    Commit,
    ClosedWon,
    ClosedLost,
    /// Disqualified before close.
    Disqualified,
}

/// Loss-reason taxonomy (for closed-lost analysis).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LossReason {
    Price,
    /// Lost to a named competitor.
    Competitor,
    Timing,
    /// No budget allocated.
    NoBudget,
    /// Product gap.
    ProductFit,
    /// No clear pain / business case.
    NoChampion,
    /// Reorganisation / personnel change killed it.
    AccountChange,
    /// No-decision / status quo wins.
    NoDecision,
    Other,
}

/// Source / inbound channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OpportunitySource {
    Inbound,
    OutboundCold,
    Referral,
    Partner,
    Event,
    /// Existing customer expansion.
    Expansion,
    Renewal,
    Other,
}

/// One competitor in the deal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CompetitorEntry {
    pub name: String,
    /// Whether they're the incumbent.
    pub incumbent: bool,
    /// Free-form notes (positioning vs them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Sales opportunity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Opportunity {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// PathRef to the customer / prospect (customer.rs).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["customer"])))]
    pub account: PathRef,
    pub name: String,
    pub stage: OpportunityStage,
    pub source: OpportunitySource,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// Deal currency + amount (annual contract value).
    pub currency: IsoCurrency,
    pub amount: f64,
    /// Win probability (0.0–1.0).
    pub probability: f64,
    /// Target close date.
    pub close_date: IsoDate,
    /// PathRef to the proposed pricing plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["pricing-plan"])))]
    pub proposed_plan_ref: Option<PathRef>,
    pub competitors: Vec<CompetitorEntry>,
    /// PathRefs to associated activities (calls, demos, emails).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub activity_refs: Vec<PathRef>,
    /// Closed-lost reason (only set when stage == ClosedLost).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loss_reason: Option<LossReason>,
    /// Free-form lost narrative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loss_detail: Option<String>,
    pub created_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<IsoDate>,
}

impl Opportunity {
    /// Weighted amount = amount × probability.
    pub fn weighted_amount(&self) -> f64 {
        self.amount * self.probability
    }

    /// Whether the deal is open (still in pipeline).
    pub fn is_open(&self) -> bool {
        !matches!(
            self.stage,
            OpportunityStage::ClosedWon
                | OpportunityStage::ClosedLost
                | OpportunityStage::Disqualified
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_opportunity() -> Opportunity {
        Opportunity {
            id: PathRef("market/opportunities/sample-annual-2026".into()),
            account: PathRef("market/customers/sample-gmbh".into()),
            name: "Sample Business Plan H1".into(),
            stage: OpportunityStage::Negotiation,
            source: OpportunitySource::Inbound,
            owner: PathRef("people/team/sales-rep".into()),
            currency: IsoCurrency("EUR".into()),
            amount: 24_000.0,
            probability: 0.7,
            close_date: IsoDate("2026-07-15".into()),
            proposed_plan_ref: Some(PathRef("product/plans/annual-2026".into())),
            competitors: vec![CompetitorEntry {
                name: "Internal build".into(),
                incumbent: true,
                notes: Some("Build-vs-buy: positioned with TCO + time-to-value".into()),
            }],
            activity_refs: vec![],
            loss_reason: None,
            loss_detail: None,
            created_at: IsoDate("2026-05-01".into()),
            closed_at: None,
        }
    }

    #[test]
    fn stage_orderable() {
        assert!(OpportunityStage::Commit > OpportunityStage::Discovery);
    }

    #[test]
    fn weighted_amount() {
        let o = sample_opportunity();
        assert!((o.weighted_amount() - 16_800.0).abs() < 1e-9);
    }

    #[test]
    fn is_open_true_when_negotiating() {
        let o = sample_opportunity();
        assert!(o.is_open());
    }

    #[test]
    fn is_open_false_when_closed_won() {
        let mut o = sample_opportunity();
        o.stage = OpportunityStage::ClosedWon;
        assert!(!o.is_open());
    }
}
