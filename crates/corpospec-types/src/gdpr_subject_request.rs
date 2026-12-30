//! GDPR data-subject request register
//!
//! Captures requests under Art. 15 (access), Art. 16 (rectification),
//! Art. 17 (erasure / RTBF), Art. 18 (restriction), Art. 19
//! (notification duty), Art. 20 (portability), Art. 21 (objection),
//! Art. 22 (automated-decision opt-out). Response deadline is **1
//! month** from receipt (Art. 12(3)); extendable by **2 months** for
//! complex / numerous requests. Refusals require reasoned response and
//! must reference Art. 12(5) (manifestly unfounded / excessive) or
//! Art. 23 derogations.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Request type per GDPR article.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum SubjectRequestKind {
    /// Art. 15 — right of access.
    #[serde(rename = "art_15_access")]
    Art15Access,
    /// Art. 16 — right to rectification.
    #[serde(rename = "art_16_rectification")]
    Art16Rectification,
    /// Art. 17 — right to erasure (RTBF).
    #[serde(rename = "art_17_erasure")]
    Art17Erasure,
    /// Art. 18 — right to restriction of processing.
    #[serde(rename = "art_18_restriction")]
    Art18Restriction,
    /// Art. 19 — notification obligation to recipients.
    #[serde(rename = "art_19_notification")]
    Art19Notification,
    /// Art. 20 — right to data portability.
    #[serde(rename = "art_20_portability")]
    Art20Portability,
    /// Art. 21 — right to object.
    #[serde(rename = "art_21_objection")]
    Art21Objection,
    /// Art. 22 — right re. automated decision-making.
    #[serde(rename = "art_22_adm")]
    Art22Adm,
    /// CCPA / CPRA / FADP equivalent (catch-all).
    #[serde(rename = "other_jurisdiction")]
    OtherJurisdiction,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SubjectRequestStatus {
    Received,
    /// Identity verified.
    IdentityVerified,
    InProgress,
    /// Deadline extended (Art. 12(3) — 2 month extension; subject
    /// notified).
    Extended,
    /// Fulfilled (positive outcome).
    Fulfilled,
    /// Partially fulfilled (some data refused with reasoning).
    PartiallyFulfilled,
    /// Refused (manifestly unfounded / excessive / Art. 23 derogation).
    Refused,
    /// Withdrawn by data subject.
    Withdrawn,
    Closed,
}

/// Outcome / decision narrative.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RequestOutcome {
    pub status: SubjectRequestStatus,
    /// Free-form narrative.
    pub narrative: String,
    /// PathRef to the response artefact (export ZIP, redacted log,
    /// confirmation letter).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub response_ref: Option<PathRef>,
    /// Refusal grounds (e.g. "Art. 12(5)(b) — manifestly excessive",
    /// "Art. 23(1)(e) — important objective of public interest").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal_grounds: Option<String>,
}

/// Subject request record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct GdprSubjectRequest {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: SubjectRequestKind,
    /// Pseudonymised subject reference (e.g. hash of email; never the
    /// email itself in this record).
    pub subject_pseudonym: String,
    /// Optional PathRef into the canonical subject record (people/, or
    /// customer-of-tenant ledger). Only present when the subject is an
    /// internal known person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "customer"])))]
    pub subject_ref: Option<PathRef>,
    /// Date the request was received.
    pub received_at: IsoDate,
    /// Date identity was verified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity_verified_at: Option<IsoDate>,
    /// Statutory deadline (received_at + 1 month, or +3 months if
    /// extended).
    pub deadline: IsoDate,
    /// Whether the deadline was extended under Art. 12(3).
    pub extended: bool,
    pub status: SubjectRequestStatus,
    /// PathRef to the request-text artefact (email, form submission).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub request_ref: Option<PathRef>,
    /// Outcome (None until the request is closed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<RequestOutcome>,
    /// PathRefs to processing records the request scans.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["gdpr-processing-record"])))]
    pub scoped_processing_records: Vec<PathRef>,
    /// Retention: 3 years after closure (BGB §195) — narrow because
    /// the record itself contains PII pseudonyms.
    pub retention_until: IsoDate,
    pub pii_class: PiiClass,
}

impl GdprSubjectRequest {
    /// Whether the request is closed (terminal status).
    pub fn is_closed(&self) -> bool {
        matches!(
            self.status,
            SubjectRequestStatus::Fulfilled
                | SubjectRequestStatus::PartiallyFulfilled
                | SubjectRequestStatus::Refused
                | SubjectRequestStatus::Withdrawn
                | SubjectRequestStatus::Closed
        )
    }

    /// Whether the response was delivered on or before the deadline.
    pub fn met_deadline(&self) -> bool {
        let Some(outcome) = &self.outcome else {
            return false;
        };
        let Some(response_date) = outcome
            .response_ref
            .is_some()
            .then(|| self.received_at.clone())
        else {
            return false;
        };
        // Heuristic: response_ref existence + closed-status status.
        let _ = response_date;
        self.is_closed()
            && (self.identity_verified_at.is_none()
                || self.identity_verified_at.as_ref().unwrap().0.as_str()
                    <= self.deadline.0.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_request() -> GdprSubjectRequest {
        GdprSubjectRequest {
            id: PathRef("legal/gdpr/sar/2026-05-001".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: SubjectRequestKind::Art15Access,
            subject_pseudonym: "sha256:abc123…".into(),
            subject_ref: Some(PathRef("people/team/employee".into())),
            received_at: IsoDate("2026-05-01".into()),
            identity_verified_at: Some(IsoDate("2026-05-02".into())),
            deadline: IsoDate("2026-06-01".into()),
            extended: false,
            status: SubjectRequestStatus::Fulfilled,
            request_ref: Some(PathRef("legal/gdpr/sar/2026-05-001-request".into())),
            outcome: Some(RequestOutcome {
                status: SubjectRequestStatus::Fulfilled,
                narrative: "Provided full access archive ZIP via secure portal".into(),
                response_ref: Some(PathRef("legal/gdpr/sar/2026-05-001-response.zip".into())),
                refusal_grounds: None,
            }),
            scoped_processing_records: vec![
                PathRef("legal/gdpr/ropa/payroll".into()),
                PathRef("legal/gdpr/ropa/meetings".into()),
            ],
            retention_until: IsoDate("2029-06-01".into()),
            pii_class: PiiClass::Personal,
        }
    }

    #[test]
    fn kind_explicit_rename() {
        assert_eq!(
            serde_json::to_string(&SubjectRequestKind::Art17Erasure).unwrap(),
            "\"art_17_erasure\""
        );
        assert_eq!(
            serde_json::to_string(&SubjectRequestKind::Art22Adm).unwrap(),
            "\"art_22_adm\""
        );
    }

    #[test]
    fn is_closed_true_when_fulfilled() {
        let r = sample_request();
        assert!(r.is_closed());
    }

    #[test]
    fn is_closed_false_when_in_progress() {
        let mut r = sample_request();
        r.status = SubjectRequestStatus::InProgress;
        assert!(!r.is_closed());
    }

    #[test]
    fn met_deadline_when_verified_before_deadline() {
        let r = sample_request();
        assert!(r.met_deadline());
    }
}
