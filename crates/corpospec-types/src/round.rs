//! Fundraising round lifecycle
//!
//! Wraps one or more instrument issuances (a Wandeldarlehen with three
//! tranches is one Round with one instrument and three EquityTransactions).
//! Carries stage + valuation anchors + lead/co-investors + DD room +
//! term-sheet PathRef + use-of-funds + KPIs to next round.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Fundraising lifecycle stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RoundStage {
    /// Assembling deck, financials, DD room.
    Preparation,
    /// Actively introducing the round to investors.
    Pitching,
    /// At least one TermSheet signed or under negotiation.
    TermSheet,
    /// Investor DD active.
    DueDiligence,
    /// Subscription agreements / convertible-note instruments being
    /// signed.
    Signing,
    /// Wire transfers in progress.
    Closing,
    /// All committed funds wired, share issuances posted.
    Closed,
    /// Round abandoned before close.
    Aborted,
    /// Rolled into a subsequent round (e.g. extension).
    Superseded,
}

/// Valuation range with low / anchor / high triple.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ValuationRange {
    pub low: MonetaryAmount,
    pub anchor: MonetaryAmount,
    pub high: MonetaryAmount,
}

/// KPI target the round aims to deliver before the next round.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct NextRoundTarget {
    /// PathRef into a MetricDefinition.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric"])))]
    pub metric_ref: PathRef,
    pub target: f64,
    pub achieve_by: IsoDate,
}

/// Fundraising round record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Round {
    /// PathRef identifier, conventionally `entity/equity/rounds/<slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Issuing entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Round name (e.g. "Pre-Seed Wandeldarlehen 2026", "Seed 2027",
    /// "Series A 2028").
    pub name: String,
    /// Current stage.
    pub stage: RoundStage,
    /// Instrument family (when known).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instrument_type: Option<String>,
    /// Target raise amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_amount: Option<MonetaryAmount>,
    /// Signed term-sheet committed amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committed_amount: Option<MonetaryAmount>,
    /// Cash in the bank.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wired_amount: Option<MonetaryAmount>,
    /// Pre-money valuation range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_money_valuation: Option<ValuationRange>,
    /// Post-money valuation range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_money_valuation: Option<ValuationRange>,
    /// Valuation cap for SAFE / convertible (low/anchor/high triple).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_range: Option<ValuationRange>,
    /// Discount rate (e.g. 0.20 = 20%) for SAFE / convertible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discount_rate: Option<f64>,
    /// PathRef into the lead investor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub lead_investor: Option<PathRef>,
    /// PathRefs into co-investors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub co_investors: Vec<PathRef>,
    /// Target close date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_close_date: Option<IsoDate>,
    /// Actual close date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual_close_date: Option<IsoDate>,
    /// PathRef into the executed TermSheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["term-sheet"])))]
    pub term_sheet_ref: Option<PathRef>,
    /// Reference to the use-of-funds record for this round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["use-of-funds"])))]
    pub use_of_funds_ref: Option<PathRef>,
    /// Reference to the due diligence data room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub dd_room_ref: Option<PathRef>,
    /// PathRefs into related BDR records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub related_decisions: Vec<PathRef>,
    /// PathRefs into EquityTransaction records (derivable but persisted
    /// for browse).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["equity-transaction"])))]
    pub transactions: Vec<PathRef>,
    /// KPI targets to next round.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next_round_targets: Vec<NextRoundTarget>,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Round {
    /// Whether the round is in an active fundraising state.
    pub fn is_active(&self) -> bool {
        matches!(
            self.stage,
            RoundStage::Preparation
                | RoundStage::Pitching
                | RoundStage::TermSheet
                | RoundStage::DueDiligence
                | RoundStage::Signing
                | RoundStage::Closing
        )
    }

    /// Whether the round has reached terminal state.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self.stage,
            RoundStage::Closed | RoundStage::Aborted | RoundStage::Superseded
        )
    }

    /// Percent funded against target (committed / target).
    pub fn committed_pct(&self) -> Option<f64> {
        match (&self.committed_amount, &self.target_amount) {
            (Some(c), Some(t)) if t.amount > 0.0 => Some((c.amount / t.amount) * 100.0),
            _ => None,
        }
    }

    /// Percent funded against target (wired / target).
    pub fn wired_pct(&self) -> Option<f64> {
        match (&self.wired_amount, &self.target_amount) {
            (Some(w), Some(t)) if t.amount > 0.0 => Some((w.amount / t.amount) * 100.0),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_round() -> Round {
        Round {
            id: PathRef("entity/equity/rounds/pre-seed-2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            name: "Pre-Seed Wandeldarlehen 2026".into(),
            stage: RoundStage::Pitching,
            instrument_type: Some("wandeldarlehen".into()),
            target_amount: Some(MonetaryAmount {
                amount: 2_000_000.0,
                currency: IsoCurrency("EUR".into()),
            }),
            committed_amount: Some(MonetaryAmount {
                amount: 500_000.0,
                currency: IsoCurrency("EUR".into()),
            }),
            wired_amount: None,
            pre_money_valuation: None,
            post_money_valuation: None,
            cap_range: Some(ValuationRange {
                low: MonetaryAmount {
                    amount: 12_000_000.0,
                    currency: IsoCurrency("EUR".into()),
                },
                anchor: MonetaryAmount {
                    amount: 16_500_000.0,
                    currency: IsoCurrency("EUR".into()),
                },
                high: MonetaryAmount {
                    amount: 20_000_000.0,
                    currency: IsoCurrency("EUR".into()),
                },
            }),
            discount_rate: Some(0.20),
            lead_investor: Some(PathRef("entity/equity/investors/fund-a".into())),
            co_investors: vec![],
            target_close_date: Some(IsoDate("2026-07-30".into())),
            actual_close_date: None,
            term_sheet_ref: None,
            use_of_funds_ref: None,
            dd_room_ref: None,
            related_decisions: vec![PathRef("governance/decisions/0001-sample".into())],
            transactions: vec![],
            next_round_targets: vec![],
            note: None,
        }
    }

    #[test]
    fn is_active_in_progress_states() {
        let mut r = sample_round();
        for stage in [
            RoundStage::Preparation,
            RoundStage::Pitching,
            RoundStage::TermSheet,
            RoundStage::DueDiligence,
            RoundStage::Signing,
            RoundStage::Closing,
        ] {
            r.stage = stage;
            assert!(r.is_active(), "expected active for {:?}", stage);
            assert!(!r.is_terminal());
        }
    }

    #[test]
    fn is_terminal_for_closed_aborted_superseded() {
        let mut r = sample_round();
        for stage in [
            RoundStage::Closed,
            RoundStage::Aborted,
            RoundStage::Superseded,
        ] {
            r.stage = stage;
            assert!(r.is_terminal(), "expected terminal for {:?}", stage);
            assert!(!r.is_active());
        }
    }

    #[test]
    fn committed_pct_computes() {
        let r = sample_round();
        assert_eq!(r.committed_pct(), Some(25.0)); // 500k of 2M
    }

    #[test]
    fn wired_pct_is_none_when_unwired() {
        let r = sample_round();
        assert_eq!(r.wired_pct(), None);
    }
}
