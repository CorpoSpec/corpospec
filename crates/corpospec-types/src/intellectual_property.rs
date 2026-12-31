//! Intellectual property records, registrations and renewal dates.
//!
//! The recorded dates support reminders and a status check. They cannot
//! establish title, enforceability or the accounting value of an asset.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// IP asset kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum IpKind {
    /// Patent (invention).
    Patent,
    /// Utility model (Gebrauchsmuster — DE / JP).
    UtilityModel,
    /// Trademark.
    Trademark,
    /// Registered design / design patent.
    RegisteredDesign,
    /// Copyright (literary, software, AV).
    Copyright,
    /// Trade secret.
    TradeSecret,
    /// Domain name.
    DomainName,
    /// Plant breeders' right.
    PlantVariety,
    /// Database right (EU 96/9/EC sui generis).
    DatabaseRight,
    /// Geographic indication.
    GeographicIndication,
    /// Open-source project (we maintain).
    OpenSourceProject,
}

/// IP-asset lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum IpStatus {
    /// Pending application.
    Pending,
    /// Granted / registered.
    Granted,
    /// Renewed.
    Renewed,
    /// Lapsed (failed renewal / fees).
    Lapsed,
    /// Abandoned by us.
    Abandoned,
    /// Cancelled / revoked.
    Cancelled,
    /// Expired (term elapsed).
    Expired,
    /// Sold / assigned.
    Assigned,
}

/// Registry under which the IP is registered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum IpRegistry {
    /// European Patent Office.
    Epo,
    /// US Patent and Trademark Office.
    Uspto,
    /// Japan Patent Office.
    Jpo,
    /// China National Intellectual Property Administration.
    Cnipa,
    /// World IP Organization (PCT / Madrid).
    Wipo,
    /// EU Intellectual Property Office (EUTM, Community Design).
    Euipo,
    /// Deutsches Patent- und Markenamt.
    Dpma,
    /// UK IPO.
    UkIpo,
    /// US Copyright Office.
    UsCopyrightOffice,
    /// Domain registrar.
    DomainRegistrar,
    /// No registry (trade secret, OSS).
    None,
    Other,
}

/// Holder of the IP.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IpHolder {
    /// PathRef to the entity owning the asset.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub assignee: PathRef,
    /// Co-owners (PathRefs to entities or natural persons).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub co_owners: Vec<PathRef>,
    /// Licensees (PathRefs to vendor / customer / partner).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor", "customer"])))]
    pub licensees: Vec<PathRef>,
}

/// IP asset record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IntellectualProperty {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub kind: IpKind,
    pub status: IpStatus,
    pub registry: IpRegistry,
    pub jurisdiction: IsoCountry,
    /// Application / registration number.
    pub registration_number: String,
    /// Public title (patent title, mark text, work title).
    pub title: String,
    /// Inventor / creator (PathRefs to people).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub inventors: Vec<PathRef>,
    pub holder: IpHolder,
    pub filing_date: IsoDate,
    /// Date of grant / registration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant_date: Option<IsoDate>,
    /// Statutory expiry (e.g. patent: filing+20y; TM: registration+10y
    /// renewable; copyright: author's life+70y).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiry_date: Option<IsoDate>,
    /// Next renewal / maintenance fee date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_renewal_due: Option<IsoDate>,
    /// Classification codes (e.g. IPC / CPC / Nice Class).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classification_codes: Vec<String>,
    /// PathRef to underlying product / brand the IP protects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product", "brand-portfolio"])))]
    pub protects_refs: Vec<PathRef>,
    /// PathRef to the registration certificate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub certificate_ref: Option<PathRef>,
    /// IP-management vendor (PathRef into vendor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor"])))]
    pub managing_agent: Option<PathRef>,
    /// Balance-sheet recognition (IAS 38 acquired IP).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book_value_currency: Option<IsoCurrency>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book_value: Option<f64>,
    pub confidentiality: Confidentiality,
}

impl IntellectualProperty {
    /// Screen the recorded status and dates. Require a grant or renewal,
    /// a grant day on or after filing and a query day from grant through
    /// any stated expiry, inclusive. A missing grant date is insufficient.
    /// This cannot reconstruct status history or establish legal rights.
    pub fn is_in_force(&self, today: &IsoDate) -> bool {
        matches!(self.status, IpStatus::Granted | IpStatus::Renewed)
            && self.grant_date.as_ref().is_some_and(|grant| {
                crate::calendar::days_between(&self.filing_date, grant).is_some_and(|gap| gap >= 0)
                    && crate::calendar::contains(grant, self.expiry_date.as_ref(), today)
            })
    }

    /// Check the scheduled renewal date from today through `days` ahead,
    /// inclusive. A date reminder is independent of the current status.
    pub fn renewal_within_days(&self, today: &IsoDate, days: i64) -> bool {
        self.next_renewal_due
            .as_ref()
            .is_some_and(|due| crate::calendar::within_days(today, due, days))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ip() -> IntellectualProperty {
        IntellectualProperty {
            id: PathRef("ip/trademarks/eutm-demo".into()),
            kind: IpKind::Trademark,
            status: IpStatus::Granted,
            registry: IpRegistry::Euipo,
            jurisdiction: IsoCountry("DE".into()),
            registration_number: "EUTM-018765432".into(),
            title: "DEMO".into(),
            inventors: vec![PathRef("people/team/member".into())],
            holder: IpHolder {
                assignee: PathRef("entity/sample-entity".into()),
                co_owners: vec![],
                licensees: vec![],
            },
            filing_date: IsoDate("2025-06-01".into()),
            grant_date: Some(IsoDate("2025-12-01".into())),
            expiry_date: Some(IsoDate("2035-06-01".into())),
            next_renewal_due: Some(IsoDate("2035-06-01".into())),
            classification_codes: vec!["Class 9".into(), "Class 42".into()],
            protects_refs: vec![PathRef("brand/demo".into())],
            certificate_ref: Some(PathRef("ip/certificates/eutm-018765432.pdf".into())),
            managing_agent: Some(PathRef("vendors/ip-firm/example".into())),
            book_value_currency: None,
            book_value: None,
            confidentiality: Confidentiality::Public,
        }
    }

    #[test]
    fn is_in_force_when_granted_and_not_expired() {
        let i = sample_ip();
        assert!(i.is_in_force(&IsoDate("2030-01-01".into())));
    }

    #[test]
    fn is_in_force_false_after_expiry() {
        let i = sample_ip();
        assert!(!i.is_in_force(&IsoDate("2036-01-01".into())));
    }

    #[test]
    fn renewal_within_180d_false_when_far() {
        let i = sample_ip();
        assert!(!i.renewal_within_days(&IsoDate("2030-01-01".into()), 180));
    }

    #[test]
    fn renewal_within_180d_true_when_near() {
        let i = sample_ip();
        // 2035-06-01 - 2035-01-01 = 151 days
        assert!(i.renewal_within_days(&IsoDate("2035-01-01".into()), 180));
    }

    #[test]
    fn force_requires_recorded_and_chronological_grant_evidence() {
        let mut asset = sample_ip();
        let today = IsoDate("2025-12-01".into());
        assert!(!asset.is_in_force(&IsoDate("2025-11-30".into())));
        assert!(asset.is_in_force(&today));
        assert!(asset.is_in_force(&IsoDate("2035-06-01".into())));
        assert!(!asset.is_in_force(&IsoDate("2035-06-02".into())));
        assert!(!asset.is_in_force(&IsoDate("2026-02-29".into())));
        asset.status = IpStatus::Pending;
        assert!(!asset.is_in_force(&today));
        asset.status = IpStatus::Renewed;
        assert!(asset.is_in_force(&today));
        asset.expiry_date = Some(IsoDate("2035-06-31".into()));
        assert!(!asset.is_in_force(&today));
        asset.expiry_date = None;
        assert!(asset.is_in_force(&today));
        asset.grant_date = Some(IsoDate("2025-05-31".into()));
        assert!(!asset.is_in_force(&today));
        asset.grant_date = None;
        assert!(!asset.is_in_force(&today));
    }

    #[test]
    fn renewal_is_a_forward_window_including_both_boundaries() {
        let mut asset = sample_ip();
        asset.next_renewal_due = Some(IsoDate("2027-01-01".into()));
        for (today, days, expected) in [
            ("2026-12-31", 0, false),
            ("2026-12-31", 1, true),
            ("2027-01-01", 0, true),
            ("2027-01-01", -1, false),
            ("2027-01-02", i64::MAX, false),
            ("2026-12-32", 1, false),
        ] {
            assert_eq!(
                asset.renewal_within_days(&IsoDate(today.into()), days),
                expected
            );
        }
        asset.next_renewal_due = None;
        assert!(!asset.renewal_within_days(&IsoDate("2026-12-31".into()), 1));
    }
}
