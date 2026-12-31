//! Pricing plan / subscription tier
//!
//! Captures the menu of subscription tiers offered to customers
//! (B2B + B2C). Feeds the customer-of-tenant ledger (customer.rs) and
//! the opportunity pipeline (opportunity.rs). Plan versions are
//! append-only — once a plan is offered to a customer, a new version
//! is created rather than mutating in place (preserves the
//! customer's grandfathered terms).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Plan tier (matches customer.rs::CustomerTier).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PlanTier {
    /// Free / trial.
    Free,
    Starter,
    Growth,
    Business,
    Enterprise,
    Strategic,
    /// Education-discount tier.
    Education,
    /// Non-profit-discount tier.
    NonProfit,
}

/// Billing period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BillingPeriod {
    Monthly,
    Quarterly,
    Annual,
    /// Multi-year (typically 2-3 year with discount).
    Biennial,
    Triennial,
    /// One-off / perpetual licence.
    OneOff,
}

/// Per-unit pricing dimension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PricingDimension {
    /// Flat fee.
    Flat,
    /// Per seat / user.
    PerSeat,
    /// Per usage unit (API call, MAU, GB).
    Usage,
    /// Tiered (volume-bracket pricing).
    Tiered,
    /// Volume (single rate for full quantity, descending).
    Volume,
    /// Custom (negotiated; per-line items).
    Custom,
}

/// Plan lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    Draft,
    Active,
    Deprecated,
    /// Sunset (no new sales, existing customers grandfathered).
    Sunset,
    Retired,
}

/// Usage cap (soft / hard / overage).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct UsageLimit {
    /// Dimension label (e.g. "seats", "monthly_active_users",
    /// "api_calls_per_month", "storage_gb").
    pub dimension: String,
    /// Soft limit (warning) — None ⇒ no soft limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft_limit: Option<f64>,
    /// Hard limit (enforced) — None ⇒ unlimited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard_limit: Option<f64>,
    /// Overage price per extra unit (None ⇒ blocks).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overage_price_per_unit: Option<f64>,
}

/// Tiered pricing bracket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PricingBracket {
    /// Minimum quantity for this bracket (inclusive).
    pub from_units: f64,
    /// Maximum quantity (None ⇒ unbounded top).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_units: Option<f64>,
    /// Unit price within this bracket.
    pub unit_price: f64,
}

/// Pricing plan record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PricingPlan {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub tier: PlanTier,
    /// Plan version (Semver).
    pub version: Semver,
    /// Display name (e.g. "Business — Annual 2026").
    pub display_name: String,
    pub description: String,
    /// Whether the plan is publicly listed or sales-led only.
    pub publicly_listed: bool,
    pub currency: IsoCurrency,
    pub billing_period: BillingPeriod,
    pub pricing_dimension: PricingDimension,
    /// Base price per period (per dimensional unit if non-flat).
    pub base_price_per_period: f64,
    /// Tiered or Volume rates. A one-off Usage plan with no base charge or
    /// priced overage can declare one open bracket starting at the first unit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub brackets: Vec<PricingBracket>,
    /// Usage dimensions + limits.
    pub usage_limits: Vec<UsageLimit>,
    /// Feature gates included (capability flag strings).
    pub features: Vec<String>,
    /// Annual price-escalation pct (e.g. 5.0 for 5%/year on renewal).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annual_escalation_pct: Option<f64>,
    /// Lock-in / minimum commitment period in months.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_in_months: Option<i32>,
    /// Cancellation notice ISO 8601 duration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancellation_notice: Option<String>,
    pub status: PlanStatus,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
    /// PathRef to legal templates (subscription agreement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub template_subscription_ref: Option<PathRef>,
}

impl PricingPlan {
    /// A one-off Usage plan can charge for each completed unit starting
    /// with the first. A single rate cannot express stepped or additive fees.
    pub fn single_usage_rate(&self) -> Option<f64> {
        let [rate] = self.brackets.as_slice() else {
            return None;
        };
        (self.billing_period == BillingPeriod::OneOff
            && self.pricing_dimension == PricingDimension::Usage
            && self.base_price_per_period == 0.0
            && rate.from_units == 1.0
            && rate.to_units.is_none()
            && rate.unit_price.is_finite()
            && rate.unit_price >= 0.0
            && self
                .usage_limits
                .iter()
                .all(|l| l.overage_price_per_unit.is_none()))
        .then_some(rate.unit_price)
    }

    /// Return the fixed price per purchased unit when a one-off plan can
    /// substantiate the same rate over the offer's entire quantity range.
    /// A flat release purchases one instance per unit, whereas a recurring
    /// flat subscription carries one fee across its billing period. A
    /// negotiated fee, stepped tariff or overage requires separate terms.
    pub fn one_off_offer_rate(&self, minimum: f64) -> Option<f64> {
        if self.billing_period != BillingPeriod::OneOff
            || !minimum.is_finite()
            || minimum < 0.0
            || self
                .usage_limits
                .iter()
                .any(|l| l.overage_price_per_unit.is_some())
        {
            return None;
        }
        let rate = match (self.pricing_dimension, self.brackets.as_slice()) {
            (PricingDimension::Usage, [_]) if minimum >= 1.0 => self.single_usage_rate()?,
            (PricingDimension::Volume, [rate])
                if self.base_price_per_period == 0.0
                    && rate.to_units.is_none()
                    && (0.0..=minimum).contains(&rate.from_units) =>
            {
                rate.unit_price
            }
            (PricingDimension::Flat | PricingDimension::Usage | PricingDimension::PerSeat, []) => {
                self.base_price_per_period
            }
            _ => return None,
        };
        (rate.is_finite() && rate >= 0.0).then_some(rate)
    }

    /// Total list price for the stated quantity without discounts. This is
    /// a pricing estimate. Use exact order amounts for settlement controls.
    pub fn list_price_for_units(&self, units: f64) -> f64 {
        if let Some(rate) = self.one_off_offer_rate(units) {
            return rate * units;
        }
        match self.pricing_dimension {
            PricingDimension::Flat => self.base_price_per_period,
            PricingDimension::PerSeat | PricingDimension::Usage => {
                self.base_price_per_period * units
            }
            PricingDimension::Tiered => self
                .brackets
                .iter()
                .map(|b| {
                    let lo = b.from_units;
                    let hi = b.to_units.unwrap_or(f64::INFINITY);
                    let band_units = (units.min(hi) - lo).max(0.0);
                    band_units * b.unit_price
                })
                .sum::<f64>(),
            PricingDimension::Volume => {
                // Find the bracket containing `units` and apply its rate
                // to the full quantity.
                let rate = self
                    .brackets
                    .iter()
                    .filter(|b| {
                        units >= b.from_units && units <= b.to_units.unwrap_or(f64::INFINITY)
                    })
                    .map(|b| b.unit_price)
                    .next()
                    .unwrap_or(self.base_price_per_period);
                rate * units
            }
            PricingDimension::Custom => self.base_price_per_period,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_plan() -> PricingPlan {
        PricingPlan {
            id: PathRef("product/plans/annual-2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            tier: PlanTier::Business,
            version: Semver("1.0.0".into()),
            display_name: "Annual plan".into(),
            description: "Includes training and email support.".into(),
            publicly_listed: true,
            currency: IsoCurrency("EUR".into()),
            billing_period: BillingPeriod::Annual,
            pricing_dimension: PricingDimension::PerSeat,
            base_price_per_period: 120.0,
            brackets: vec![],
            usage_limits: vec![
                UsageLimit {
                    dimension: "seats".into(),
                    soft_limit: Some(50.0),
                    hard_limit: Some(100.0),
                    overage_price_per_unit: Some(150.0),
                },
                UsageLimit {
                    dimension: "api_calls_per_month".into(),
                    soft_limit: Some(800_000.0),
                    hard_limit: Some(1_000_000.0),
                    overage_price_per_unit: Some(0.001),
                },
            ],
            features: vec![
                "sso_saml".into(),
                "audit_log".into(),
                "voice_agent".into(),
                "custom_branding".into(),
            ],
            annual_escalation_pct: Some(5.0),
            lock_in_months: Some(12),
            cancellation_notice: Some("P30D".into()),
            status: PlanStatus::Active,
            effective_from: IsoDate("2026-01-01".into()),
            effective_to: None,
            template_subscription_ref: Some(PathRef("legal/templates/business-tos-2026".into())),
        }
    }

    #[test]
    fn list_price_per_seat() {
        let p = sample_plan();
        // 25 seats × 120/seat = 3000
        assert!((p.list_price_for_units(25.0) - 3_000.0).abs() < 1e-9);
    }

    #[test]
    fn single_usage_price_applies_per_settled_hire() {
        let plan: PricingPlan = serde_yaml::from_str(include_str!(
            "../../../examples/relay/commercial/plans/day-hire.yaml"
        ))
        .unwrap();
        assert_eq!(plan.list_price_for_units(0.0), 0.0);
        assert_eq!(plan.list_price_for_units(1.0), 15.0);
        assert_eq!(plan.list_price_for_units(76.0), 1_140.0);
        assert_eq!(plan.list_price_for_units(38.0), 570.0);
        // A zero base is not a declaration of free usage.
        let mut ordinary = plan;
        ordinary.brackets.clear();
        ordinary.base_price_per_period = 3.0;
        assert_eq!(ordinary.list_price_for_units(2.0), 6.0);
    }

    #[test]
    fn single_usage_rate_does_not_infer_prices_for_complex_plans() {
        let mut plan = PricingPlan {
            billing_period: BillingPeriod::OneOff,
            pricing_dimension: PricingDimension::Usage,
            base_price_per_period: 0.0,
            brackets: vec![PricingBracket {
                from_units: 1.0,
                to_units: None,
                unit_price: 15.0,
            }],
            ..sample_plan()
        };
        assert_eq!(plan.single_usage_rate(), None);
        plan.usage_limits.clear();
        assert_eq!(plan.single_usage_rate(), Some(15.0));
        plan.brackets[0].to_units = Some(20.0);
        assert_eq!(plan.single_usage_rate(), None);
        plan.brackets[0].to_units = None;
        plan.base_price_per_period = 3.0;
        assert_eq!(plan.single_usage_rate(), None);
        plan.base_price_per_period = 0.0;
        plan.brackets.push(plan.brackets[0].clone());
        assert_eq!(plan.single_usage_rate(), None);
    }

    #[test]
    fn flat_one_off_plans_charge_per_purchase_but_subscriptions_charge_once() {
        let mut plan: PricingPlan = serde_yaml::from_str(include_str!(
            "../../../examples/forge/commercial/plans/m42-contract.yaml"
        ))
        .unwrap();
        assert_eq!(plan.one_off_offer_rate(120.0), Some(68.0));
        assert_eq!(plan.list_price_for_units(360.0), 24_480.0);
        plan.billing_period = BillingPeriod::Monthly;
        assert_eq!(plan.one_off_offer_rate(120.0), None);
        assert_eq!(plan.list_price_for_units(360.0), 68.0);
        plan.billing_period = BillingPeriod::OneOff;
        plan.pricing_dimension = PricingDimension::Custom;
        assert_eq!(plan.one_off_offer_rate(1.0), None);
        plan.pricing_dimension = PricingDimension::Usage;
        plan.usage_limits = sample_plan().usage_limits;
        assert_eq!(plan.one_off_offer_rate(120.0), None);
        plan.usage_limits.clear();
        plan.base_price_per_period = 0.0;
        plan.pricing_dimension = PricingDimension::Volume;
        plan.brackets.push(PricingBracket {
            from_units: 120.0,
            to_units: None,
            unit_price: 68.0,
        });
        assert_eq!(plan.one_off_offer_rate(120.0), Some(68.0));
        assert_eq!(plan.one_off_offer_rate(119.0), None);
        assert_eq!(plan.one_off_offer_rate(f64::NAN), None);
    }

    #[test]
    fn list_price_volume_bracket() {
        let p = PricingPlan {
            pricing_dimension: PricingDimension::Volume,
            brackets: vec![
                PricingBracket {
                    from_units: 0.0,
                    to_units: Some(9.0),
                    unit_price: 200.0,
                },
                PricingBracket {
                    from_units: 10.0,
                    to_units: Some(49.0),
                    unit_price: 150.0,
                },
                PricingBracket {
                    from_units: 50.0,
                    to_units: None,
                    unit_price: 100.0,
                },
            ],
            ..sample_plan()
        };
        // 30 units in middle bracket → 30 × 150 = 4500
        assert!((p.list_price_for_units(30.0) - 4_500.0).abs() < 1e-9);
        // 60 units in top bracket → 60 × 100 = 6000
        assert!((p.list_price_for_units(60.0) - 6_000.0).abs() < 1e-9);
    }
}
