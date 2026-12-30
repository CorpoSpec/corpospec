//! Marketing campaign
//!
//! Captures a marketing initiative: paid acquisition, content series,
//! event sponsorship, partnership co-marketing. Aligns with the
//! Forrester / SiriusDecisions demand-waterfall stages (Inquiry →
//! MQL → SAL → SQL → Opportunity → Closed-Won) for revenue
//! attribution. GDPR Art. 6(1)(f) (legitimate interest) and Art. 21
//! (right to object) govern marketing-data processing — referenced
//! via `consent_record.rs` for opt-in channels.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Marketing channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CampaignChannel {
    /// Search / display ads.
    Paid,
    /// Email marketing.
    Email,
    /// Owned content + SEO.
    Content,
    /// Social media organic.
    Social,
    /// Influencer / creator collaboration.
    Influencer,
    /// Event / conference sponsorship.
    Event,
    /// Webinar.
    Webinar,
    /// Partner / co-marketing.
    Partner,
    /// Referral programme.
    Referral,
    /// Account-based marketing (ABM).
    Abm,
    /// PR / press.
    Pr,
    /// Direct mail.
    DirectMail,
    /// Outbound sales-development.
    Outbound,
    /// Field / community.
    Community,
}

/// Objective.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CampaignObjective {
    /// Brand awareness.
    Awareness,
    /// Pipeline generation.
    LeadGeneration,
    /// Demand creation in target accounts.
    DemandGeneration,
    /// Existing-customer retention.
    Retention,
    /// Expansion in existing accounts.
    Expansion,
    /// Reactivation.
    Reactivation,
    /// Event-attendance driving.
    Event,
    /// Talent / employer brand.
    EmployerBrand,
}

/// Attribution model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AttributionModel {
    /// 100% credit to the first touch.
    FirstTouch,
    /// 100% credit to the last touch.
    LastTouch,
    /// Equal credit to all touches.
    Linear,
    /// Higher weight to later touches.
    TimeDecay,
    /// U-shape (40-20-40 / first-middle-last).
    PositionBased,
    /// W-shape (lead-create + opp-create + close).
    WShape,
    /// Data-driven (ML-determined weights).
    DataDriven,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MarketingCampaignStatus {
    Planned,
    Running,
    Paused,
    Completed,
    Cancelled,
}

/// MarketingCampaign result metrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CampaignResults {
    pub impressions: i64,
    pub clicks: i64,
    pub conversions: i64,
    /// MQL count (Marketing-Qualified Leads).
    pub mqls: i32,
    /// SQL count (Sales-Qualified Leads).
    pub sqls: i32,
    /// Opportunities created (PathRefs into opportunity.rs).
    pub opportunities_created: i32,
    /// Closed-won deals (deal count).
    pub closed_won: i32,
    /// Revenue attributed (currency in campaign).
    pub revenue_attributed: f64,
}

impl Default for CampaignResults {
    fn default() -> Self {
        Self {
            impressions: 0,
            clicks: 0,
            conversions: 0,
            mqls: 0,
            sqls: 0,
            opportunities_created: 0,
            closed_won: 0,
            revenue_attributed: 0.0,
        }
    }
}

/// Marketing campaign record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MarketingCampaign {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub name: String,
    pub channel: CampaignChannel,
    pub objective: CampaignObjective,
    pub status: MarketingCampaignStatus,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub owner: PathRef,
    pub start_date: IsoDate,
    pub end_date: IsoDate,
    /// Budget allocation.
    pub budget_currency: IsoCurrency,
    pub budget_amount: f64,
    /// Actual spend to date.
    pub actual_spend: f64,
    pub target_audience: String,
    /// UTM source / medium / campaign for tracking.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utm_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utm_medium: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utm_campaign: Option<String>,
    pub attribution_model: AttributionModel,
    pub results: CampaignResults,
    /// PathRefs to creative assets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["content-asset"])))]
    pub creative_refs: Vec<PathRef>,
    /// PathRefs to BDR / brand approvals.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr", "brand-portfolio"])))]
    pub approvals_refs: Vec<PathRef>,
    /// Privacy basis (e.g. "consent — opted in via newsletter form",
    /// "legitimate interest — existing customer base").
    pub privacy_basis: String,
}

impl MarketingCampaign {
    /// Customer-acquisition cost (spend / closed-won deals).
    pub fn cac(&self) -> Option<f64> {
        if self.results.closed_won == 0 {
            None
        } else {
            Some(self.actual_spend / self.results.closed_won as f64)
        }
    }

    /// Return on ad spend (revenue / spend).
    pub fn roas(&self) -> Option<f64> {
        if self.actual_spend == 0.0 {
            None
        } else {
            Some(self.results.revenue_attributed / self.actual_spend)
        }
    }

    /// Conversion rate (conversions / clicks).
    pub fn conversion_rate(&self) -> Option<f64> {
        if self.results.clicks == 0 {
            None
        } else {
            Some(self.results.conversions as f64 / self.results.clicks as f64)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_campaign() -> MarketingCampaign {
        MarketingCampaign {
            id: PathRef("market/campaigns/2026-q2-new-release".into()),
            entity: PathRef("entity/sample-entity".into()),
            name: "Annual product update".into(),
            channel: CampaignChannel::Content,
            objective: CampaignObjective::Awareness,
            status: MarketingCampaignStatus::Running,
            owner: PathRef("people/team/marketing-lead".into()),
            start_date: IsoDate("2026-05-01".into()),
            end_date: IsoDate("2026-07-31".into()),
            budget_currency: IsoCurrency("EUR".into()),
            budget_amount: 50_000.0,
            actual_spend: 18_000.0,
            target_audience: "Existing customers and partners".into(),
            utm_source: Some("new-release".into()),
            utm_medium: Some("content".into()),
            utm_campaign: Some("release".into()),
            attribution_model: AttributionModel::WShape,
            results: CampaignResults {
                impressions: 120_000,
                clicks: 4_200,
                conversions: 380,
                mqls: 92,
                sqls: 31,
                opportunities_created: 12,
                closed_won: 3,
                revenue_attributed: 84_000.0,
            },
            creative_refs: vec![PathRef("market/creative/sample-release-blog".into())],
            approvals_refs: vec![],
            privacy_basis: "Legitimate interest — content marketing to public audience; opt-out via unsubscribe.".into(),
        }
    }

    #[test]
    fn cac_with_closed_won() {
        let c = sample_campaign();
        let cac = c.cac().unwrap();
        assert!((cac - 6_000.0).abs() < 1e-9);
    }

    #[test]
    fn cac_none_with_zero_won() {
        let mut c = sample_campaign();
        c.results.closed_won = 0;
        assert!(c.cac().is_none());
    }

    #[test]
    fn roas_computes() {
        let c = sample_campaign();
        let roas = c.roas().unwrap();
        // 84k / 18k ≈ 4.667
        assert!((roas - (84_000.0 / 18_000.0)).abs() < 1e-9);
    }

    #[test]
    fn conversion_rate_computes() {
        let c = sample_campaign();
        let cr = c.conversion_rate().unwrap();
        // 380 / 4200 = 0.0905
        assert!((cr - (380.0 / 4_200.0)).abs() < 1e-9);
    }
}
