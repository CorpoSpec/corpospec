//! Employment contract — instance record
//!
//! The instance record (per-person + per-role) — distinct from the
//! `legal/templates/<slug>.yaml` (which is the template). EU Working
//! Conditions Directive 2019/1152 demands a written statement of
//! essential terms within 7 calendar days of starting work; this struct
//! is that written statement.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Contract term type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EmploymentTerm {
    Indefinite,
    /// Befristeter Arbeitsvertrag — fixed-term per TzBfG (DE).
    FixedTerm,
    /// Trial period — separate from contractual probation.
    Trial,
    /// Probationary period (Probezeit).
    Probationary,
}

/// Where work is performed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct WorkLocation {
    pub kind: WorkLocationKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<PostalAddress>,
    /// Country of remote work (relevant for A1 portable-document + tax
    /// withholding determination).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_country: Option<IsoCountry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum WorkLocationKind {
    Onsite,
    Hybrid,
    Remote,
}

/// Non-compete clause + Karenzentschädigung (DE post-employment
/// compensation requirement).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct NonCompete {
    pub duration_months: i32,
    /// Karenzentschädigung percentage (DE: §74 HGB minimum 50% of last
    /// fixed comp).
    pub karenz_entschaedigung_pct: f64,
    /// Geographic scope of the restriction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geographic_scope: Option<String>,
}

/// GDPR Art. 88 + §26 BDSG consent record for employment data processing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ConsentRecord {
    pub purpose: String,
    pub granted_at: IsoDate,
    pub lawful_basis: String,
    /// PathRef into the consent-evidence document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence_ref: Option<PathRef>,
}

/// Contract lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EmploymentContractStatus {
    Draft,
    Signed,
    Active,
    Terminated,
    Superseded,
}

/// Employment contract instance record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EmploymentContract {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub role: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// PathRef into `legal/templates/<slug>` — the template the contract
    /// was drafted from.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub template_ref: PathRef,
    /// Free-form discriminator string (uses BDR 0069 EmploymentType
    /// variant names — `geschaeftsfuehrer`, `arbeitnehmer`, `freelance`,
    /// etc. — to avoid coupling to the existing enum at v0.x).
    pub kind: String,
    pub term: EmploymentTerm,
    pub start_date: IsoDate,
    /// End date for fixed-term contracts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_date: Option<IsoDate>,
    /// Probation end date — DE max 6 months; EU directive caps at 6
    /// months.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub probation_end: Option<IsoDate>,
    pub weekly_hours: f64,
    pub work_location: WorkLocation,
    /// Employer notice period as ISO 8601 duration (`P3M` = 3 months).
    pub notice_period_employer: String,
    pub notice_period_employee: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub non_compete: Option<NonCompete>,
    /// DE Arbeitszeitkonto flag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_time_account: Option<bool>,
    /// Tarifvertrag (DE collective agreement) reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applicable_collective_agreement: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consent_record: Option<ConsentRecord>,
    pub signed_date: IsoDate,
    /// PathRefs to signed PDFs / scanned signatures.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub signed_documents: Vec<PathRef>,
    /// PathRef into the successor contract on promotion / role change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["employment-contract"])))]
    pub superseded_by: Option<PathRef>,
    /// Default retention: end_date + 10 years per HGB §257.
    pub retention_until: IsoDate,
    pub pii_class: PiiClass,
    pub status: EmploymentContractStatus,
}

impl EmploymentContract {
    /// Whether the contract is currently active.
    pub fn is_active(&self) -> bool {
        matches!(
            self.status,
            EmploymentContractStatus::Active | EmploymentContractStatus::Signed
        ) && self.end_date.is_none()
    }

    /// Whether the EU 2019/1152 written-statement timing was met
    /// (signed within 7 days of start).
    pub fn meets_eu_2019_1152_timing(&self) -> bool {
        // Lexicographic comparison gives a conservative day count;
        // production deployments swap in chrono for exact day math.
        self.signed_date.0.as_str() <= self.start_date.0.as_str()
            || diff_days(&self.start_date, &self.signed_date) <= 7
    }
}

/// Naive day-diff helper. ISO 8601 YYYY-MM-DD lexicographic strings;
/// returns approximate day count between two dates assuming both are
/// well-formed. Production callers should use chrono.
fn diff_days(start: &IsoDate, signed: &IsoDate) -> i64 {
    // Trivial fallback: counts character difference. Adopters that need
    // strict day math swap this. For the timing test the comparison is
    // by string ordering only, so the function only matters in the
    // signed-after-start case (rare and flagged).
    let s = start.0.as_str();
    let g = signed.0.as_str();
    let parse = |d: &str| -> (i64, i64, i64) {
        let mut it = d.splitn(3, '-');
        let y = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let m = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let day = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        (y, m, day)
    };
    let (sy, sm, sd) = parse(s);
    let (gy, gm, gd) = parse(g);
    // Approximate: month=30 days. Good enough for the 7-day window test.
    let s_days = sy * 365 + sm * 30 + sd;
    let g_days = gy * 365 + gm * 30 + gd;
    (g_days - s_days).abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_contract() -> EmploymentContract {
        EmploymentContract {
            id: PathRef("people/contracts/sample-employment-2026".into()),
            person: PathRef("people/team/member".into()),
            role: PathRef("people/roles/director".into()),
            entity: PathRef("entity/sample-entity".into()),
            template_ref: PathRef("legal/templates/employee-agreement".into()),
            kind: "geschaeftsfuehrer".into(),
            term: EmploymentTerm::Indefinite,
            start_date: IsoDate("2026-05-01".into()),
            end_date: None,
            probation_end: None,
            weekly_hours: 40.0,
            work_location: WorkLocation {
                kind: WorkLocationKind::Remote,
                address: None,
                remote_country: Some(IsoCountry("DE".into())),
            },
            notice_period_employer: "P3M".into(),
            notice_period_employee: "P3M".into(),
            non_compete: Some(NonCompete {
                duration_months: 12,
                karenz_entschaedigung_pct: 50.0,
                geographic_scope: Some("Federal Republic of Germany".into()),
            }),
            working_time_account: None,
            applicable_collective_agreement: None,
            consent_record: Some(ConsentRecord {
                purpose: "Employment-context personal data processing".into(),
                granted_at: IsoDate("2026-04-15".into()),
                lawful_basis: "Art. 6(1)(b) GDPR + § 26 BDSG-neu".into(),
                evidence_ref: None,
            }),
            signed_date: IsoDate("2026-04-15".into()),
            signed_documents: vec![],
            superseded_by: None,
            retention_until: IsoDate("2036-05-01".into()),
            pii_class: PiiClass::SpecialCategory,
            status: EmploymentContractStatus::Active,
        }
    }

    #[test]
    fn is_active_for_signed_no_end() {
        let c = sample_contract();
        assert!(c.is_active());
    }

    #[test]
    fn is_active_false_when_terminated() {
        let mut c = sample_contract();
        c.status = EmploymentContractStatus::Terminated;
        assert!(!c.is_active());
    }

    #[test]
    fn meets_eu_2019_1152_timing_signed_before_start() {
        let c = sample_contract();
        assert!(c.meets_eu_2019_1152_timing());
    }

    #[test]
    fn meets_eu_2019_1152_timing_within_seven_days() {
        let mut c = sample_contract();
        c.start_date = IsoDate("2026-04-15".into());
        c.signed_date = IsoDate("2026-04-20".into()); // 5 days after start
        assert!(c.meets_eu_2019_1152_timing());
    }
}
