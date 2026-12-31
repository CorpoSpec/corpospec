//! Employee equity plan terms
//!
//! ASC 718 / IFRS 2 / §19a EStG / Rule 701 (US) / Section 102 (IL) all
//! demand structured plan terms (pool sizing, vesting default, strike
//! basis, exercise window, acceleration, change-of-control treatment).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Plan type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OptionPlanType {
    /// US Incentive Stock Option (IRC §422).
    Iso,
    /// US Non-Qualified Stock Option.
    Nso,
    /// Restricted Stock Unit.
    Rsu,
    /// Restricted Stock Award.
    Rsa,
    /// US Employee Stock Option Plan.
    Esop,
    /// German Virtual Stock Option Plan (phantom equity).
    Vsop,
    /// Phantom equity (cash-settled, no actual shares).
    Phantom,
    /// US LLC profit interest (carry-like equity).
    ProfitInterest,
}

/// Basis the pool size is measured against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PoolReferenceBasis {
    CurrentOutstanding,
    PostMoneyFullyDiluted,
    PreMoneyFullyDiluted,
}

/// Strike-price basis at grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StrikePriceBasis {
    /// US §409A valuation.
    #[serde(rename = "409a")]
    FourOhNineA,
    /// Fair market value at grant.
    Fmv,
    /// Nominal price (e.g. €1 per share).
    Nominal,
    /// Par value.
    Par,
    /// Growth-share threshold (UK variant).
    GrowthShareThreshold,
}

/// Change-of-control treatment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ChangeOfControlTreatment {
    /// 100% accelerate on change of control alone (rare for new plans).
    SingleTriggerFull,
    /// Accelerate only on change of control AND termination without cause.
    DoubleTrigger,
    /// Pro-rata acceleration based on time served.
    ProRataAcceleration,
    /// No acceleration; vesting continues as scheduled.
    NoAcceleration,
}

/// Per-event tax-treatment table entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TaxTreatmentEntry {
    /// Human-readable treatment statement.
    pub treatment: String,
    /// Statute citation (e.g. `"§ 19a Abs. 4 EStG"`, `"IRC §422"`).
    pub citation: String,
}

/// Per-event tax-treatment table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TaxTreatmentTable {
    pub grant: TaxTreatmentEntry,
    pub vesting: TaxTreatmentEntry,
    pub exercise: TaxTreatmentEntry,
    pub payout: TaxTreatmentEntry,
}

/// Conversion behaviour when the parent entity flips legal form
/// (e.g. BDR 0042 GmbH → Delaware C-Corp).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FlipConversion {
    /// Whether grants convert at flip.
    pub converts: bool,
    /// Target plan type after flip.
    pub target_plan_type: Option<OptionPlanType>,
    /// Free-form note on the mechanics.
    pub note: Option<String>,
}

/// Plan status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OptionPlanStatus {
    Draft,
    Active,
    Frozen,
    Terminated,
}

/// Vesting schedule default for the plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DefaultVesting {
    pub total_months: i32,
    pub cliff_months: i32,
    pub frequency_months: i32,
    /// Whether grants vest 1/n monthly after cliff (true) or all-at-once
    /// at cliff (false).
    pub monthly_after_cliff: bool,
}

/// Employee equity plan record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct OptionPlan {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub name: String,
    pub plan_type: OptionPlanType,
    /// Pool as percentage of fully-diluted shares.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool_size_pct: Option<f64>,
    /// Pool size in absolute shares.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool_size_shares: Option<i64>,
    pub pool_reference_basis: PoolReferenceBasis,
    pub governing_jurisdiction: IsoCountry,
    pub tax_treatment: TaxTreatmentTable,
    pub vesting_default: DefaultVesting,
    pub strike_price_basis: StrikePriceBasis,
    /// Default exercise window after termination (months).
    pub exercise_window_post_termination_months: i32,
    /// Whether early exercise is allowed.
    pub early_exercise_allowed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer_restrictions: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clawback_provisions: Option<String>,
    pub change_of_control_treatment: ChangeOfControlTreatment,
    /// Behaviour at corporate-form conversion (BDR 0042 C-Corp flip).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversion_at_flip: Option<FlipConversion>,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["option-plan"])))]
    pub superseded_by: Option<PathRef>,
    pub status: OptionPlanStatus,
    /// Policy decision setting the pool target. Individual grants and the
    /// governing resolution retain their own approval requirements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub pool_decision: Option<PathRef>,
    /// PathRef into the governing Gesellschafterbeschluss.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["resolution"])))]
    pub governing_resolution: Option<PathRef>,
}

impl OptionPlan {
    /// Whether the plan is currently issuing grants.
    pub fn is_active(&self) -> bool {
        self.status == OptionPlanStatus::Active
    }

    /// Whether the plan declares a sized pool (either pct or absolute).
    pub fn has_pool_size(&self) -> bool {
        self.pool_size_pct.is_some() || self.pool_size_shares.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_plan() -> OptionPlan {
        OptionPlan {
            id: PathRef("entity/equity/option-plans/vsop-2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            name: "Demo VSOP 2026".into(),
            plan_type: OptionPlanType::Vsop,
            pool_size_pct: Some(15.0),
            pool_size_shares: None,
            pool_reference_basis: PoolReferenceBasis::PostMoneyFullyDiluted,
            governing_jurisdiction: IsoCountry("DE".into()),
            tax_treatment: TaxTreatmentTable {
                grant: TaxTreatmentEntry {
                    treatment: "No taxation at grant".into(),
                    citation: "§ 19a Abs. 4 EStG".into(),
                },
                vesting: TaxTreatmentEntry {
                    treatment: "No taxation at vesting".into(),
                    citation: "§ 19a Abs. 4 EStG".into(),
                },
                exercise: TaxTreatmentEntry {
                    treatment: "No taxation at exercise".into(),
                    citation: "§ 19a Abs. 4 EStG".into(),
                },
                payout: TaxTreatmentEntry {
                    treatment: "Taxed as wages at exit/liquidity".into(),
                    citation: "§ 19a Abs. 4 Satz 3 EStG".into(),
                },
            },
            vesting_default: DefaultVesting {
                total_months: 48,
                cliff_months: 12,
                frequency_months: 1,
                monthly_after_cliff: true,
            },
            strike_price_basis: StrikePriceBasis::Fmv,
            exercise_window_post_termination_months: 12,
            early_exercise_allowed: false,
            transfer_restrictions: Some("Non-transferable".into()),
            clawback_provisions: None,
            change_of_control_treatment: ChangeOfControlTreatment::DoubleTrigger,
            conversion_at_flip: Some(FlipConversion {
                converts: true,
                target_plan_type: Some(OptionPlanType::Iso),
                note: Some("VSOP converts to US ISO at Delaware flip".into()),
            }),
            effective_from: IsoDate("2026-05-25".into()),
            superseded_by: None,
            status: OptionPlanStatus::Active,
            pool_decision: None,
            governing_resolution: None,
        }
    }

    #[test]
    fn strike_basis_serializes() {
        // 409a serialised with rename
        assert_eq!(
            serde_json::to_string(&StrikePriceBasis::FourOhNineA).unwrap(),
            "\"409a\""
        );
        assert_eq!(
            serde_json::to_string(&StrikePriceBasis::GrowthShareThreshold).unwrap(),
            "\"growth_share_threshold\""
        );
    }

    #[test]
    fn pool_reference_basis_serializes() {
        assert_eq!(
            serde_json::to_string(&PoolReferenceBasis::PostMoneyFullyDiluted).unwrap(),
            "\"post_money_fully_diluted\""
        );
    }

    #[test]
    fn is_active_for_active_status() {
        let p = sample_plan();
        assert!(p.is_active());
    }

    #[test]
    fn is_active_false_when_frozen() {
        let mut p = sample_plan();
        p.status = OptionPlanStatus::Frozen;
        assert!(!p.is_active());
    }

    #[test]
    fn has_pool_size_true_when_pct_set() {
        let p = sample_plan();
        assert!(p.has_pool_size());
    }

    #[test]
    fn has_pool_size_false_when_neither() {
        let mut p = sample_plan();
        p.pool_size_pct = None;
        p.pool_size_shares = None;
        assert!(!p.has_pool_size());
    }
}
