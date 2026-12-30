//! Term sheet — NVCA Model Documents 2024 field set
//!
//! A typed snapshot of deal economics at signing. Parents the resulting
//! StockClass / instrument creation; drives `LiquidationWaterfall`
//! modelling.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Liquidation preference shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LiquidationPreference {
    /// Preference multiple (e.g. 1.0 = 1x, 2.0 = 2x).
    pub multiple: f64,
    /// Whether participating (double-dip) or non-participating
    /// (preference OR conversion, not both).
    pub participating: bool,
    /// Participation cap multiple (when participating + capped).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participation_cap_multiple: Option<f64>,
    /// Seniority rank — 1 = most senior. Higher numbers = more
    /// subordinated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seniority: Option<i32>,
}

/// Dividend treatment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DividendType {
    /// Cumulative — unpaid dividends accrue.
    Cumulative,
    /// Non-cumulative — unpaid dividends do not carry forward.
    NonCumulative,
    /// No dividend.
    None,
}

/// Dividend terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DividendTerms {
    #[serde(rename = "type")]
    pub kind: DividendType,
    /// Annual dividend rate as a fraction (e.g. 0.08 = 8%).
    pub rate: f64,
    /// Whether unpaid dividends compound (Payment-in-Kind).
    pub pik: bool,
}

/// Anti-dilution protection — Aaker/NVCA standard variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TermSheetAntiDilution {
    /// Broad-based weighted-average (most common NVCA standard).
    BroadBasedWeightedAverage,
    /// Narrow-based weighted-average.
    NarrowBasedWeightedAverage,
    /// Full ratchet (rare; very investor-favourable).
    FullRatchet,
    /// No anti-dilution protection.
    None,
}

/// Voting basis on preferred shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VotingBasis {
    /// Preferred votes on an as-converted-to-common basis.
    AsConverted,
    /// Per-share voting (1 share = 1 vote).
    PerShare,
}

/// Voting rights granted to the preferred class.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct VotingRights {
    pub voting_basis: VotingBasis,
    /// Class threshold required to pass certain matters (e.g. 75%).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub special_voting_threshold_pct: Option<f64>,
    /// Free-form prose on board-election mechanics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board_election: Option<String>,
}

/// Board composition mandated by the term sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BoardComposition {
    pub seats_total: i32,
    pub investor_seats: i32,
    pub founder_seats: i32,
    pub independent_seats: i32,
    pub observer_seats: i32,
}

/// Drag-along terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DragAlong {
    /// Approval threshold percentage required to invoke drag-along.
    pub threshold_pct: f64,
    /// Whether founder consent is required in addition to threshold.
    pub founder_consent_required: bool,
}

/// Information rights cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum InfoCadence {
    Monthly,
    Quarterly,
    Annual,
}

/// Information rights granted to the preferred class.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InfoRights {
    pub cadence: InfoCadence,
    pub financials: bool,
    pub kpi: bool,
    pub board_materials: bool,
}

/// No-shop / exclusivity terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct NoShop {
    pub duration_days: i32,
    pub exclusivity: bool,
}

/// Term-sheet record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TermSheet {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["round"])))]
    pub round_ref: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub issued_date: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_date: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiration_date: Option<IsoDate>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub lead_investor: PathRef,
    pub pre_money_valuation: MonetaryAmount,
    pub post_money_valuation: MonetaryAmount,
    pub new_money: MonetaryAmount,
    /// PathRef into the StockClass to be created at closing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub new_share_class: Option<PathRef>,
    pub liquidation_preference: LiquidationPreference,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dividend: Option<DividendTerms>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anti_dilution: Option<TermSheetAntiDilution>,
    /// Conversion ratio (defaults to 1.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversion_ratio: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voting_rights: Option<VotingRights>,
    /// NVCA Section 3 protective-provisions list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub protective_provisions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board_composition: Option<BoardComposition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drag_along: Option<DragAlong>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_along: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rofr: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_emptive_rights: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info_rights: Option<InfoRights>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_shop: Option<NoShop>,
    /// Cap on company-reimbursed investor legal expenses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expenses_cap: Option<MonetaryAmount>,
    /// Post-close option-pool target as percent of post-money fully-
    /// diluted. Drives pre-close pool top-up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_pool_post_close_pct: Option<f64>,
    /// Provisions that bind even on non-final term sheets
    /// (confidentiality, no-shop, expenses).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub binding_provisions: Vec<String>,
    pub governing_law: IsoCountry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl TermSheet {
    /// Whether the term sheet has been countersigned.
    pub fn is_signed(&self) -> bool {
        self.signed_date.is_some()
    }

    /// Implied premium of post-money over pre-money + new money. Should
    /// be ~0 for a well-formed term sheet.
    pub fn valuation_premium(&self) -> f64 {
        self.post_money_valuation.amount - (self.pre_money_valuation.amount + self.new_money.amount)
    }

    /// Whether pre-money + new money == post-money within 0.01 tolerance.
    pub fn valuation_reconciles(&self) -> bool {
        self.valuation_premium().abs() < 0.01
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn term_sheet_roundtrip() {
        let ts = TermSheet {
            id: PathRef("legal/term-sheets/series-a-2028".into()),
            round_ref: PathRef("entity/equity/rounds/series-a-2028".into()),
            entity: PathRef("entity/sample-entity".into()),
            issued_date: IsoDate("2028-03-15".into()),
            signed_date: Some(IsoDate("2028-04-01".into())),
            expiration_date: None,
            lead_investor: PathRef("entity/equity/investors/lead-investor".into()),
            pre_money_valuation: MonetaryAmount {
                amount: 18_000_000.0,
                currency: IsoCurrency("EUR".into()),
            },
            post_money_valuation: MonetaryAmount {
                amount: 24_000_000.0,
                currency: IsoCurrency("EUR".into()),
            },
            new_money: MonetaryAmount {
                amount: 6_000_000.0,
                currency: IsoCurrency("EUR".into()),
            },
            new_share_class: Some(PathRef(
                "entity/equity/stock-classes/series-a-preferred".into(),
            )),
            liquidation_preference: LiquidationPreference {
                multiple: 1.0,
                participating: false,
                participation_cap_multiple: None,
                seniority: Some(1),
            },
            dividend: None,
            anti_dilution: Some(TermSheetAntiDilution::BroadBasedWeightedAverage),
            conversion_ratio: Some(1.0),
            voting_rights: Some(VotingRights {
                voting_basis: VotingBasis::AsConverted,
                special_voting_threshold_pct: Some(75.0),
                board_election: None,
            }),
            protective_provisions: vec![
                "Merger / sale of substantially all assets".into(),
                "Liquidation, dissolution, winding up".into(),
            ],
            board_composition: Some(BoardComposition {
                seats_total: 5,
                investor_seats: 2,
                founder_seats: 2,
                independent_seats: 1,
                observer_seats: 1,
            }),
            drag_along: Some(DragAlong {
                threshold_pct: 50.0,
                founder_consent_required: true,
            }),
            tag_along: Some(true),
            rofr: Some(true),
            pre_emptive_rights: Some(true),
            info_rights: Some(InfoRights {
                cadence: InfoCadence::Quarterly,
                financials: true,
                kpi: true,
                board_materials: true,
            }),
            no_shop: Some(NoShop {
                duration_days: 45,
                exclusivity: true,
            }),
            expenses_cap: Some(MonetaryAmount {
                amount: 50_000.0,
                currency: IsoCurrency("EUR".into()),
            }),
            option_pool_post_close_pct: Some(15.0),
            binding_provisions: vec!["Confidentiality".into(), "No-Shop".into()],
            governing_law: IsoCountry("DE".into()),
            note: None,
        };
        let json = serde_json::to_string(&ts).unwrap();
        let parsed: TermSheet = serde_json::from_str(&json).unwrap();
        assert_eq!(ts, parsed);
        assert!(ts.is_signed());
        assert!(ts.valuation_reconciles());
    }

    #[test]
    fn valuation_reconciles_detects_mismatch() {
        let ts = TermSheet {
            id: PathRef("legal/term-sheets/a".into()),
            round_ref: PathRef("entity/equity/rounds/a".into()),
            entity: PathRef("entity/sample-entity".into()),
            issued_date: IsoDate("2028-03-15".into()),
            signed_date: None,
            expiration_date: None,
            lead_investor: PathRef("entity/equity/investors/x".into()),
            pre_money_valuation: MonetaryAmount {
                amount: 18_000_000.0,
                currency: IsoCurrency("EUR".into()),
            },
            post_money_valuation: MonetaryAmount {
                amount: 25_000_000.0, // intentionally wrong
                currency: IsoCurrency("EUR".into()),
            },
            new_money: MonetaryAmount {
                amount: 6_000_000.0,
                currency: IsoCurrency("EUR".into()),
            },
            new_share_class: None,
            liquidation_preference: LiquidationPreference {
                multiple: 1.0,
                participating: false,
                participation_cap_multiple: None,
                seniority: None,
            },
            dividend: None,
            anti_dilution: None,
            conversion_ratio: None,
            voting_rights: None,
            protective_provisions: vec![],
            board_composition: None,
            drag_along: None,
            tag_along: None,
            rofr: None,
            pre_emptive_rights: None,
            info_rights: None,
            no_shop: None,
            expenses_cap: None,
            option_pool_post_close_pct: None,
            binding_provisions: vec![],
            governing_law: IsoCountry("DE".into()),
            note: None,
        };
        assert!(!ts.valuation_reconciles());
        assert!(!ts.is_signed());
    }
}
