//! Cross-border tax attributes, registrations and reporting requirements for a legal entity.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Controlled-foreign-corporation regimes a parent entity may declare its
/// foreign subsidiaries against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CfcRegime {
    /// Germany §§7-14 AStG Hinzurechnungsbesteuerung.
    DeAstG,
    /// US Subpart F (IRC §§ 951-965).
    UsSubpartF,
    /// US Global Intangible Low-Taxed Income (IRC § 951A).
    UsGilti,
    /// UK Controlled Foreign Companies (TIOPA 2010 Part 9A).
    UkCfc,
    /// France Article 209 B CGI.
    Fr209b,
    /// Netherlands CFC rules (Article 13ab Vpb).
    NlCfc,
    /// Japan CFC rules (Sotsuzei).
    JpCfc,
    /// Italy CFC rules (Article 167 TUIR).
    ItCfc,
}

/// Per-regime CFC declaration for a (parent, subsidiary, period) tuple.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CfcDeclaration {
    /// Which CFC regime applies.
    pub regime: CfcRegime,
    /// Whether the entity is in scope of CFC inclusion for the period.
    pub included: bool,
    /// Statute or regulation citation.
    pub citation: String,
    /// Optional narrative — typically why a passive-income test failed or
    /// an active-business exemption was invoked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Double-taxation agreement between the entity's tax residency and
/// another jurisdiction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DbaTreaty {
    /// The treaty partner country.
    pub other_country: IsoCountry,
    /// Citation (e.g. `"DBA Germany-USA 1989"`).
    pub citation: String,
    /// Date the treaty was signed.
    pub signed_date: IsoDate,
    /// Withholding tax rate on dividends per the treaty (in percent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub withholding_dividends_pct: Option<f64>,
    /// Withholding tax rate on interest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub withholding_interest_pct: Option<f64>,
    /// Withholding tax rate on royalties.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub withholding_royalties_pct: Option<f64>,
    /// Multilateral Instrument articles that modify this DBA, when applicable.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mli_modifications: Vec<String>,
}

/// Participation-exemption regime applicable to dividends received by the
/// entity from qualifying subsidiaries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ParticipationExemption {
    /// Which participation-exemption regime applies. Free-form citation key
    /// to allow rare regimes (e.g. `"de_kstg_8b"`, `"us_drd_245a"`,
    /// `"uk_ctsa_2010_s931a"`, `"nl_deelnemingsvrijstelling"`, `"fr_regime_des_societes_meres"`).
    pub regime: String,
    /// Statute citation (e.g. `"§ 8b KStG"`, `"IRC § 245A"`).
    pub citation: String,
    /// Minimum holding threshold (percent) to qualify.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub holding_threshold_pct: Option<f64>,
    /// Minimum holding period (months) required to qualify.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holding_period_months: Option<i32>,
}

/// Cross-border tax profile per entity per fiscal year.
///
/// One record per entity. The fiscal-year scoping lives on the parent
/// `ConsolidationGroup.fiscal_year_end`; this profile is a steady-state
/// declaration that gets revised on material change (CFC inclusion flip,
/// new DBA, Pillar Two threshold crossed).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TaxProfile {
    /// Rate libraries available for this entity's payroll jurisdictions.
    /// No rate is applied to an individual solely because it is listed here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contribution_schedules: Vec<ContributionSchedule>,
    /// PathRef identifier, conventionally
    /// `entity/tax-profile/<entity-slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// The subject entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Country of tax residency for corporate income tax purposes.
    pub tax_residency: IsoCountry,
    /// OECD Model Tax Convention Art. 4(3) tie-breaker — diverges from
    /// `tax_residency` for dual-resident entities (e.g. incorporated in DE
    /// but managed from CH).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_of_effective_management: Option<IsoCountry>,
    /// Per-regime CFC determinations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cfc_status: Vec<CfcDeclaration>,
    /// Active double-taxation agreements relevant to this entity.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dba_treaties: Vec<DbaTreaty>,
    /// OECD Pillar Two in-scope flag (GloBE rules apply to groups with
    /// €750M+ consolidated revenue in 2 of 4 preceding fiscal years).
    /// Required field once Pillar Two is in force for the consolidation
    /// parent; null otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pillar_two_inscope: Option<bool>,
    /// Per GloBE Art. 5 jurisdiction effective tax rate, expressed as a
    /// percent. Used to compute top-up tax against the 15% minimum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub pillar_two_jurisdiction_etr: Option<f64>,
    /// Reportable top-up tax under Pillar Two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pillar_two_top_up_tax: Option<MonetaryAmount>,
    /// Participation-exemption regime, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participation_exemption: Option<ParticipationExemption>,
    /// PathRef into the entity that is the head of the VAT group, when
    /// this entity is part of an Organschaft / UK VAT group / Italy IVA di
    /// gruppo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub vat_group: Option<PathRef>,
    /// PathRef into the entity that is the head of the corporate
    /// tax-consolidation group (DE körperschaftsteuerliche Organschaft /
    /// US consolidated return / FR intégration fiscale).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub tax_consolidation_group: Option<PathRef>,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// One entity's reference rates for a jurisdiction, assessment currency and year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ContributionSchedule {
    #[cfg_attr(feature="schema",schemars(extend("x-corpospec-ref"=["entity"])))]
    pub employer: PathRef,
    pub jurisdiction: IsoCountry,
    pub assessment_currency: IsoCurrency,
    pub effective_year: i32,
    #[cfg_attr(feature="schema",schemars(extend("x-corpospec-ref"=["statutory-contribution"]), length(min=1)))]
    pub rules: Vec<PathRef>,
}

impl TaxProfile {
    /// Whether the entity is in a CFC inclusion under any declared regime.
    pub fn is_cfc_included(&self) -> bool {
        self.cfc_status.iter().any(|c| c.included)
    }

    /// The countries this entity has DBA coverage with.
    pub fn dba_countries(&self) -> Vec<&IsoCountry> {
        self.dba_treaties.iter().map(|t| &t.other_country).collect()
    }

    /// Whether a top-up tax under Pillar Two is reportable.
    pub fn has_pillar_two_top_up(&self) -> bool {
        self.pillar_two_inscope.unwrap_or(false) && self.pillar_two_top_up_tax.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_profile() -> TaxProfile {
        TaxProfile {
            id: PathRef("entity/tax-profile/sample-entity".into()),
            entity: PathRef("entity/sample-entity".into()),
            tax_residency: IsoCountry("DE".into()),
            place_of_effective_management: Some(IsoCountry("DE".into())),
            cfc_status: vec![],
            contribution_schedules: vec![],
            dba_treaties: vec![DbaTreaty {
                other_country: IsoCountry("US".into()),
                citation: "DBA Germany-USA 1989, MLI revised 2021".into(),
                signed_date: IsoDate("1989-08-29".into()),
                withholding_dividends_pct: Some(15.0),
                withholding_interest_pct: Some(0.0),
                withholding_royalties_pct: Some(0.0),
                mli_modifications: vec!["Art. 7 PPT".into()],
            }],
            pillar_two_inscope: Some(false),
            pillar_two_jurisdiction_etr: None,
            pillar_two_top_up_tax: None,
            participation_exemption: Some(ParticipationExemption {
                regime: "de_kstg_8b".into(),
                citation: "§ 8b KStG".into(),
                holding_threshold_pct: Some(10.0),
                holding_period_months: Some(12),
            }),
            vat_group: None,
            tax_consolidation_group: None,
            note: None,
        }
    }

    #[test]
    fn is_cfc_included_false_when_no_inclusion() {
        let profile = sample_profile();
        assert!(!profile.is_cfc_included());
    }

    #[test]
    fn is_cfc_included_true_when_any_regime_includes() {
        let mut profile = sample_profile();
        profile.cfc_status.push(CfcDeclaration {
            regime: CfcRegime::UsGilti,
            included: true,
            citation: "IRC § 951A".into(),
            note: None,
        });
        assert!(profile.is_cfc_included());
    }

    #[test]
    fn dba_countries_collects_all_treaties() {
        let mut profile = sample_profile();
        profile.dba_treaties.push(DbaTreaty {
            other_country: IsoCountry("CH".into()),
            citation: "DBA Germany-Switzerland".into(),
            signed_date: IsoDate("1971-08-11".into()),
            withholding_dividends_pct: Some(0.0),
            withholding_interest_pct: Some(0.0),
            withholding_royalties_pct: Some(0.0),
            mli_modifications: vec![],
        });

        let countries = profile.dba_countries();
        assert_eq!(countries.len(), 2);
    }

    #[test]
    fn pillar_two_top_up_detection() {
        let mut profile = sample_profile();
        assert!(!profile.has_pillar_two_top_up());

        profile.pillar_two_inscope = Some(true);
        profile.pillar_two_top_up_tax = Some(MonetaryAmount {
            amount: 12_345.67,
            currency: IsoCurrency("EUR".into()),
        });
        assert!(profile.has_pillar_two_top_up());
    }
}
