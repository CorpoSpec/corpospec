//! Standalone consent registry — GDPR Art. 7
//! (conditions for consent) + Art. 4(11) (definition).
//!
//! Distinct from the contract-embedded ConsentRecord (in
//! `employment_contract.rs`). This pillar tracks event-level consent
//! collection across data subjects (employees, candidates, customers,
//! cookie-banner users, marketing list).
//!
//! Art. 7(1): controller must demonstrate consent was given (proof).
//! Art. 7(2): when consent is in writing concerning other matters, the
//! consent request must be presented distinguishably.
//! Art. 7(3): right of withdrawal — must be as easy as giving consent.
//! Art. 7(4): bundled consent against contract performance is not
//! freely given.
//! Recital 32: silence, pre-ticked boxes, inactivity do not constitute
//! consent.
//!
//! Maps to ePrivacy Directive cookie consent (Art. 5(3) of
//! 2002/58/EC), CCPA opt-out signals, and Brazil LGPD Art. 7(I).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Channel of capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ConsentChannel {
    /// In-product consent prompt (Cockpit).
    InApp,
    /// Cookie banner / consent management platform.
    CookieBanner,
    /// Web form / sign-up.
    WebForm,
    /// Paper / wet signature.
    Paper,
    /// Verbal (recorded with timestamp).
    Verbal,
    /// E-mail double opt-in.
    DoubleOptInEmail,
    /// API caller's authenticated consent.
    Api,
}

/// Consent purpose (one record per (subject, purpose)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ConsentPurpose {
    /// Marketing email / SMS.
    Marketing,
    /// Product analytics / event telemetry.
    Analytics,
    /// Functional cookies / session.
    Functional,
    /// Personalisation / profiling.
    Personalisation,
    /// 3rd-party ad targeting.
    Advertising,
    /// Voice / video recording.
    Recording,
    /// Biometric processing (Art. 9 special category).
    Biometric,
    /// Sharing with named third parties.
    ThirdPartySharing,
    /// Research / scientific use.
    Research,
    /// Newsletter subscription.
    Newsletter,
    Other,
}

/// Consent state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ConsentState {
    /// Subject affirmatively consented.
    Granted,
    /// Subject did not consent / opted out.
    Declined,
    /// Subject withdrew a prior consent.
    Withdrawn,
    /// Consent expired (cookie scope, time-based).
    Expired,
    /// Pending double opt-in confirmation.
    PendingConfirmation,
}

/// Standalone consent record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StandaloneConsentRecord {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// PathRef to the controller entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub controller: PathRef,
    /// Pseudonymised subject identifier (hash of email / user-id).
    pub subject_pseudonym: String,
    /// Optional PathRef into the subject (if internal). Omitted for
    /// anonymous web visitors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "customer", "lead"])))]
    pub subject_ref: Option<PathRef>,
    pub purpose: ConsentPurpose,
    /// Free-form purpose narrative shown to the subject.
    pub purpose_text: String,
    pub channel: ConsentChannel,
    pub state: ConsentState,
    /// When consent was given (None for never-granted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub granted_at: Option<IsoDate>,
    /// When consent was withdrawn (None if still in force / expired).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn_at: Option<IsoDate>,
    /// When consent expires automatically (typical cookie 13 months).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<IsoDate>,
    /// PathRef to consent evidence artefact (signed PDF, JSON of
    /// banner click, recording).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence_ref: PathRef,
    /// Version of the privacy notice presented to the subject.
    pub privacy_notice_version: String,
    /// Whether consent was bundled with a non-consent purpose
    /// (Art. 7(4) flag — informational, not necessarily blocking).
    pub bundled_with_contract: bool,
    /// Whether consent was pre-ticked / silent (Recital 32 — invalid).
    pub silent_or_pre_ticked: bool,
    /// Retention until 3 years after withdrawal (BGB §195 generic
    /// claims window).
    pub retention_until: IsoDate,
    pub pii_class: PiiClass,
}

impl StandaloneConsentRecord {
    /// Current recorded state and dates, with the expiry day inclusive.
    /// This is not a historical reconstruction of earlier choices.
    pub fn is_in_force(&self, today: &IsoDate) -> bool {
        if !matches!(self.state, ConsentState::Granted)
            || self.granted_at.as_ref().is_none_or(|day| day.0 > today.0)
            || self.withdrawn_at.is_some()
        {
            return false;
        }
        if let Some(exp) = &self.expires_at
            && today.0.as_str() > exp.0.as_str()
        {
            return false;
        }
        true
    }

    /// Legacy check of two capture flags only. It does not check the current
    /// state, evidence or legal sufficiency of a consent.
    /// Returns false if pre-ticked / silent or bundled non-distinctly
    /// with contract (Art. 7(4) failure).
    pub fn is_valid_under_gdpr(&self) -> bool {
        !self.silent_or_pre_ticked && !self.bundled_with_contract
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_consent() -> StandaloneConsentRecord {
        StandaloneConsentRecord {
            id: PathRef("legal/consents/marketing-2026-05-001".into()),
            controller: PathRef("entity/sample-entity".into()),
            subject_pseudonym: "sha256:user-employee-hash".into(),
            subject_ref: Some(PathRef("market/customers/sample-gmbh".into())),
            purpose: ConsentPurpose::Marketing,
            purpose_text: "Send product update emails ≤2× per month.".into(),
            channel: ConsentChannel::DoubleOptInEmail,
            state: ConsentState::Granted,
            granted_at: Some(IsoDate("2026-05-01".into())),
            withdrawn_at: None,
            expires_at: Some(IsoDate("2028-05-01".into())),
            evidence_ref: PathRef("legal/consents/evidence/marketing-2026-05-001.json".into()),
            privacy_notice_version: "2026-04 v1.3".into(),
            bundled_with_contract: false,
            silent_or_pre_ticked: false,
            retention_until: IsoDate("2031-05-01".into()),
            pii_class: PiiClass::Personal,
        }
    }

    #[test]
    fn is_in_force_when_granted_and_not_expired() {
        let c = sample_consent();
        assert!(c.is_in_force(&IsoDate("2027-01-01".into())));
    }

    #[test]
    fn is_in_force_requires_evidence_dates_consistent_with_grant() {
        let mut c = sample_consent();
        assert!(!c.is_in_force(&IsoDate("2026-04-30".into())));
        assert!(c.is_in_force(&IsoDate("2026-05-01".into())));
        assert!(c.is_in_force(&IsoDate("2028-05-01".into())));
        c.withdrawn_at = Some(IsoDate("2026-05-02".into()));
        assert!(!c.is_in_force(&IsoDate("2026-05-03".into())));
        c.withdrawn_at = None;
        c.granted_at = None;
        assert!(!c.is_in_force(&IsoDate("2026-05-03".into())));
    }

    #[test]
    fn is_in_force_false_when_withdrawn() {
        let mut c = sample_consent();
        c.state = ConsentState::Withdrawn;
        assert!(!c.is_in_force(&IsoDate("2027-01-01".into())));
    }

    #[test]
    fn is_in_force_false_after_expiry() {
        let c = sample_consent();
        assert!(!c.is_in_force(&IsoDate("2029-01-01".into())));
    }

    #[test]
    fn is_valid_under_gdpr_true_when_clean() {
        let c = sample_consent();
        assert!(c.is_valid_under_gdpr());
    }

    #[test]
    fn is_invalid_when_pre_ticked() {
        let mut c = sample_consent();
        c.silent_or_pre_ticked = true;
        assert!(!c.is_valid_under_gdpr());
    }

    #[test]
    fn is_invalid_when_bundled() {
        let mut c = sample_consent();
        c.bundled_with_contract = true;
        assert!(!c.is_valid_under_gdpr());
    }
}
