//! Security-incident register.
//!
//! Records detection, containment, affected systems and notifications.
//! Timing helpers compare recorded events within a declared interval.
//! The operator determines the applicable reporting obligations.

use serde::{Deserialize, Serialize};

use crate::common::*;
pub use crate::gdpr_subject_request::DeadlineStatus;

/// Incident severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum IncidentSeverity {
    /// Negligible — no PD exposed, no system impact.
    Informational,
    /// Low — minor leakage, no high-risk data.
    Low,
    /// Medium — leakage with low-risk consequences.
    Medium,
    /// High — leakage likely to cause harm.
    High,
    /// Critical — large-scale leakage, special-category data, or
    /// availability-critical outage.
    Critical,
}

/// Incident kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum IncidentKind {
    /// Confidentiality — unauthorised disclosure.
    DataBreach,
    /// Integrity — unauthorised alteration.
    DataAlteration,
    /// Availability — service disruption / DoS.
    Availability,
    /// Loss of physical / digital asset.
    AssetLoss,
    /// Account / credential compromise.
    AccountCompromise,
    /// Phishing / social-engineering successful.
    Phishing,
    /// Malware / ransomware.
    Malware,
    /// Insider threat.
    Insider,
    /// Supply-chain / vendor compromise.
    SupplyChain,
    /// Misconfiguration.
    Misconfiguration,
    /// Vulnerability exploitation.
    Exploitation,
    Other,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum IncidentStatus {
    Detected,
    Triaging,
    Confirmed,
    Contained,
    Eradicated,
    Recovering,
    Closed,
    PostMortem,
}

/// One timeline event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IncidentTimelineEvent {
    #[cfg_attr(feature = "schema", schemars(with = "crate::common::EventTime"))]
    pub at: IsoDate,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub actor: PathRef,
    pub event: String,
    /// PathRef to artefact (log excerpt, screenshot, ticket).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub artefact_ref: Option<PathRef>,
}

/// Affected-asset / data narrative.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AffectedScope {
    /// PathRefs to affected systems / services / databases.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["asset-inventory"])))]
    pub systems: Vec<PathRef>,
    /// Categories of personal data affected.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub data_categories: Vec<String>,
    /// Categories of data subjects affected.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subject_categories: Vec<String>,
    /// Approximate subject count.
    pub approximate_subject_count: i32,
    /// Approximate record count.
    pub approximate_record_count: i32,
}

/// Security incident.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SecurityIncident {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: IncidentKind,
    pub severity: IncidentSeverity,
    pub status: IncidentStatus,
    /// Title (one-line summary).
    pub title: String,
    /// Narrative summary.
    pub summary: String,
    /// When the incident was detected by us.
    pub detected_at: IsoDate,
    /// When the underlying event actually started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occurred_at: Option<IsoDate>,
    /// When the incident was contained.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contained_at: Option<IsoDate>,
    pub affected: AffectedScope,
    pub timeline: Vec<IncidentTimelineEvent>,
    /// Whether a personal-data breach (triggers Art. 33/34).
    pub is_personal_data_breach: bool,
    /// Art. 33 supervisory authority notification date (None if not
    /// notified yet / not applicable).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art33_notified_at: Option<IsoDate>,
    /// Reference to the Art. 33 filing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["regulatory-filing"])))]
    pub art33_filing_ref: Option<PathRef>,
    /// Art. 34 data-subject notification date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art34_notified_at: Option<IsoDate>,
    /// Reason Art. 34 was not invoked (when applicable).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art34_skip_reason: Option<String>,
    /// NIS2 24h early-warning timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nis2_early_warning_at: Option<IsoDate>,
    /// NIS2 72h incident-notification timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nis2_notification_at: Option<IsoDate>,
    /// NIS2 1-month final-report timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nis2_final_report_at: Option<IsoDate>,
    /// Root-cause analysis narrative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_cause: Option<String>,
    /// Lessons-learned narrative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lessons_learned: Option<String>,
    /// PathRef to the post-mortem document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["security-incident"])))]
    pub postmortem_ref: Option<PathRef>,
    /// PathRefs to follow-up issues / BDRs / runbooks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr", "runbook"])))]
    pub follow_up_refs: Vec<PathRef>,
    pub confidentiality: Confidentiality,
    pub created_at: IsoDate,
    pub last_updated: IsoDate,
}

impl SecurityIncident {
    /// Compare the two recorded days with a 72-hour interval, assuming a
    /// common clock and 24-hour days. On the third day both a shorter and
    /// a longer interval are possible. No legal conclusion is inferred.
    pub fn art33_deadline_status(&self) -> DeadlineStatus {
        let start = days_from_iso_date(&self.detected_at.0);
        let end = self
            .art33_notified_at
            .as_ref()
            .and_then(|d| days_from_iso_date(&d.0));
        match start.zip(end).map(|(a, b)| b - a) {
            Some(0..=2) => DeadlineStatus::Met,
            Some(4..) => DeadlineStatus::Missed,
            _ => DeadlineStatus::Unknown,
        }
    }

    /// True only when the recorded dates establish a notification within the interval.
    pub fn met_art33_deadline(&self) -> bool {
        self.art33_deadline_status() == DeadlineStatus::Met
    }

    /// Screening flag for a high-severity personal-data incident.
    pub fn art34_required(&self) -> bool {
        self.is_personal_data_breach
            && matches!(
                self.severity,
                IncidentSeverity::High | IncidentSeverity::Critical
            )
    }
}

/// Proleptic-Gregorian day count for an `YYYY-MM-DD` ISO 8601 date,
/// based on Howard Hinnant's "days from civil" algorithm. Returns
/// days since 1970-01-01. Exact across month and year boundaries.
///
/// Accept only complete, calendar-valid YYYY-MM-DD values.
pub(crate) fn days_from_iso_date(s: &str) -> Option<i64> {
    if s.len() != 10
        || !s.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
    {
        return None;
    }
    let mut it = s.splitn(3, '-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: i64 = it.next()?.parse().ok()?;
    let d: i64 = it.next()?.parse().ok()?;
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let last = match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if y == 0 || !(1..=last).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_off: i64 = if m > 2 { -3 } else { 9 };
    let doy = (153 * (m + m_off) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_incident() -> SecurityIncident {
        SecurityIncident {
            id: PathRef("security/incidents/2026-05-001".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: IncidentKind::DataBreach,
            severity: IncidentSeverity::High,
            status: IncidentStatus::Closed,
            title: "Misconfigured S3 bucket exposed candidate CVs".into(),
            summary: "Public S3 bucket ACL allowed unauthenticated GET for 4 hours; 23 candidate CV PDFs accessed by external bot.".into(),
            detected_at: IsoDate("2026-05-01".into()),
            occurred_at: Some(IsoDate("2026-05-01".into())),
            contained_at: Some(IsoDate("2026-05-01".into())),
            affected: AffectedScope {
                systems: vec![PathRef("infra/object-storage/recruitment".into())],
                data_categories: vec!["identity".into(), "cv_content".into()],
                subject_categories: vec!["candidates".into()],
                approximate_subject_count: 23,
                approximate_record_count: 23,
            },
            timeline: vec![
                IncidentTimelineEvent {
                    at: IsoDate("2026-05-01".into()),
                    actor: PathRef("people/team/sre".into()),
                    event: "Detected via audit log alert".into(),
                    artefact_ref: None,
                },
                IncidentTimelineEvent {
                    at: IsoDate("2026-05-01".into()),
                    actor: PathRef("people/team/sre".into()),
                    event: "ACL corrected; bucket made private".into(),
                    artefact_ref: None,
                },
            ],
            is_personal_data_breach: true,
            art33_notified_at: Some(IsoDate("2026-05-02".into())),
            art33_filing_ref: Some(PathRef("legal/gdpr/art33/2026-05-001".into())),
            art34_notified_at: Some(IsoDate("2026-05-03".into())),
            art34_skip_reason: None,
            nis2_early_warning_at: None,
            nis2_notification_at: None,
            nis2_final_report_at: None,
            root_cause: Some("Terraform module default ACL = public-read; review missed".into()),
            lessons_learned: Some("Add pre-merge tflint rule rejecting public ACLs; weekly access-pattern audit".into()),
            postmortem_ref: Some(PathRef("security/postmortems/2026-05-001".into())),
            follow_up_refs: vec![],
            confidentiality: Confidentiality::Restricted,
            created_at: IsoDate("2026-05-01".into()),
            last_updated: IsoDate("2026-05-15".into()),
        }
    }

    #[test]
    fn severity_orderable() {
        assert!(IncidentSeverity::Critical > IncidentSeverity::High);
    }

    #[test]
    fn art33_within_72h_passes() {
        let i = sample_incident();
        assert!(i.met_art33_deadline());
    }

    #[test]
    fn art33_late_detected() {
        let mut i = sample_incident();
        i.art33_notified_at = Some(IsoDate("2026-05-06".into())); // 5 days after detect
        assert!(!i.met_art33_deadline());
    }

    #[test]
    fn art33_month_boundary_correct() {
        // The previous `dy*365 + dm*30 + dd` approximation would
        // compute 31 Jan → 4 Feb as 3 days (passing the 72h check).
        // The actual difference is 4 days; this MUST fail.
        let mut i = sample_incident();
        i.detected_at = IsoDate("2026-01-31".into());
        i.art33_notified_at = Some(IsoDate("2026-02-04".into()));
        assert!(
            !i.met_art33_deadline(),
            "31 Jan to 4 Feb is 4 days; Art. 33 72h window missed"
        );
    }

    #[test]
    fn art33_year_boundary_correct() {
        // 30 Dec to 1 Jan is 2 days. Tests that the year rollover
        // does not produce a negative day diff.
        let mut i = sample_incident();
        i.detected_at = IsoDate("2026-12-30".into());
        i.art33_notified_at = Some(IsoDate("2027-01-01".into()));
        assert!(
            i.met_art33_deadline(),
            "30 Dec to 1 Jan is 2 days; within 72h window"
        );
    }

    #[test]
    fn date_only_window_is_inconclusive_at_the_boundary() {
        let mut i = sample_incident();
        i.detected_at = IsoDate("2024-02-28".into());
        for (day, expected) in [
            ("2024-02-27", DeadlineStatus::Unknown),
            ("2024-02-28", DeadlineStatus::Met),
            ("2024-02-30", DeadlineStatus::Unknown),
            ("2024-03-01", DeadlineStatus::Met),
            ("2024-03-02", DeadlineStatus::Unknown),
            ("2024-03-03", DeadlineStatus::Missed),
        ] {
            i.art33_notified_at = Some(IsoDate(day.into()));
            assert_eq!(i.art33_deadline_status(), expected, "{day}");
            assert_eq!(i.met_art33_deadline(), expected == DeadlineStatus::Met);
        }
    }

    #[test]
    fn days_from_iso_date_zero_at_epoch() {
        assert_eq!(super::days_from_iso_date("1970-01-01"), Some(0));
    }

    #[test]
    fn days_from_iso_date_handles_leap_year() {
        let feb29 = super::days_from_iso_date("2024-02-29").unwrap();
        let mar01 = super::days_from_iso_date("2024-03-01").unwrap();
        assert_eq!(mar01 - feb29, 1);
    }

    #[test]
    fn days_from_iso_date_rejects_malformed() {
        assert_eq!(super::days_from_iso_date("not-a-date"), None);
        assert_eq!(super::days_from_iso_date("2026-13-01"), None);
        assert_eq!(super::days_from_iso_date("2026-02"), None);
    }

    #[test]
    fn art34_required_for_high_severity_breach() {
        let i = sample_incident();
        assert!(i.art34_required());
    }

    #[test]
    fn art34_not_required_for_low_severity() {
        let mut i = sample_incident();
        i.severity = IncidentSeverity::Low;
        assert!(!i.art34_required());
    }
}
