//! Operating model of a legal entity. A company with several entities can combine their classifications.

use serde::{Deserialize, Serialize};

/// Operating-classification of an entity. Drives Cockpit nav filtering, MCP
/// tool exposure, and AI-agent behaviour. Snake_case on the wire (BDR 0053).
///
/// Distinct from `EntityType` (legal form: corporation, LLC, GmbH) and from
/// `EntityClass` (hierarchy role: legal-entity, brand, sub-brand,
/// product-line, trade-name). An entity is a `corporation` (legal form) of
/// class `legal-entity` (hierarchy role) running a `b2b_software` business
/// (operating model).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BusinessType {
    /// Sells software, SaaS, or developer tools to businesses. Covers web,
    /// mobile, desktop, embedded — `software` is platform-neutral. UNSTARTER
    /// itself fits this shape; so does Stripe, Datadog, Snowflake.
    B2bSoftware,
    /// Sells software or digital services to individual consumers (no
    /// physical goods, no creator-audience model). Consumer apps, games,
    /// social products.
    B2cSoftware,
    /// Sells physical goods to consumers — DTC, retail, CPG (Allbirds, See's
    /// Candies, Patagonia retail, gaming hardware).
    B2cConsumerGoods,
    /// Sells non-software services to consumers — fitness, health,
    /// hospitality, education-direct, beauty, transportation.
    B2cServices,
    /// Professional-services firm. Consultancy, agency, accounting, law,
    /// B2B managed services.
    B2bServices,
    /// Two-sided platform brokering transactions between distinct user
    /// groups. Revenue from take-rate or platform fees. Airbnb, Uber, Etsy.
    Marketplace,
    /// Audience-first business: monetises a personal-brand audience via
    /// ads, sponsorships, memberships, courses, merch. See BDR 0054.
    CreatorBusiness,
    /// Produces and sells physical goods primarily B2B. Industrial,
    /// components, raw materials, contract manufacturing.
    Manufacturing,
    /// Owns controlling stakes in operating subsidiaries; minimal direct
    /// operations of its own. Berkshire Hathaway is the canonical example.
    /// Distinguishes from `investment_vehicle` by IFRS 10:
    /// holding companies consolidate their subsidiaries.
    HoldingCompany,
    /// IFRS 10 investment-entity shape: manages capital for investor
    /// returns rather than operating control. Family office, fund GP/LP,
    /// SPV, scout fund. Exempt from consolidation under IFRS 10.
    InvestmentVehicle,
    /// Mission-driven entity whose surplus is reinvested rather than
    /// distributed. Foundation, association, charity.
    Nonprofit,
    /// Public-sector body or government-owned enterprise.
    GovernmentEntity,
}

impl BusinessType {
    /// Iterate every business-type variant in declaration order.
    pub fn all() -> &'static [BusinessType] {
        &[
            Self::B2bSoftware,
            Self::B2cSoftware,
            Self::B2cConsumerGoods,
            Self::B2cServices,
            Self::B2bServices,
            Self::Marketplace,
            Self::CreatorBusiness,
            Self::Manufacturing,
            Self::HoldingCompany,
            Self::InvestmentVehicle,
            Self::Nonprofit,
            Self::GovernmentEntity,
        ]
    }

    /// Wire identifier (snake_case). Use for JWT claims, JSON payloads,
    /// schema enum values, and any other on-the-wire format.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::B2bSoftware => "b2b_software",
            Self::B2cSoftware => "b2c_software",
            Self::B2cConsumerGoods => "b2c_consumer_goods",
            Self::B2cServices => "b2c_services",
            Self::B2bServices => "b2b_services",
            Self::Marketplace => "marketplace",
            Self::CreatorBusiness => "creator_business",
            Self::Manufacturing => "manufacturing",
            Self::HoldingCompany => "holding_company",
            Self::InvestmentVehicle => "investment_vehicle",
            Self::Nonprofit => "nonprofit",
            Self::GovernmentEntity => "government_entity",
        }
    }
}

impl std::fmt::Display for BusinessType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn business_type_as_str_matches_serialization() {
        for b in BusinessType::all() {
            let json = serde_json::to_string(b).unwrap();
            let stripped = json.trim_matches('"');
            assert_eq!(stripped, b.as_str());
        }
    }

    #[test]
    fn business_type_display() {
        assert_eq!(BusinessType::B2bSoftware.to_string(), "b2b_software");
        assert_eq!(
            BusinessType::CreatorBusiness.to_string(),
            "creator_business"
        );
        assert_eq!(BusinessType::HoldingCompany.to_string(), "holding_company");
    }

    #[test]
    fn business_type_all_returns_twelve() {
        assert_eq!(BusinessType::all().len(), 12);
    }

    #[test]
    fn business_type_all_variants_unique() {
        // Ensures `BusinessType::all()` returns distinct values; trivially
        // verifies that no copy-paste duplicate slipped into the slice.
        let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for b in BusinessType::all() {
            assert!(seen.insert(b.as_str()), "duplicate variant {}", b);
        }
        assert_eq!(seen.len(), 12);
    }
}
