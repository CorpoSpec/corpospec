//! Share certificate + share register
//!
//! §40 GmbHG Gesellschafterliste (DE) — notarial Gesellschafterliste filed
//! at Handelsregister. DGCL §158 (DE) / DGCL §202 — Delaware share-
//! certificate mechanics.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Transfer event recorded against a share certificate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TransferRecord {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stakeholder", "shareholder"])))]
    pub from_holder: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stakeholder", "shareholder"])))]
    pub to_holder: PathRef,
    pub transfer_date: IsoDate,
    /// PathRef into the EquityTransaction (kind: stock_transfer) that
    /// posted this transfer.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["equity-transaction"])))]
    pub equity_transaction: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Share-certificate record (US C-Corp / DE AG — German GmbH does not
/// issue certificates).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ShareCertificate {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub certificate_no: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub stock_class_ref: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stakeholder", "shareholder"])))]
    pub holder_ref: PathRef,
    pub quantity: i64,
    pub issue_date: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancellation_date: Option<IsoDate>,
    /// Free-form transfer restrictions (e.g. lock-up periods).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub restrictions: Vec<String>,
    /// Restrictive-legend text (US securities laws — Rule 144, ROFR
    /// language, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legend_text: Option<String>,
    /// Transfer history.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transfer_history: Vec<TransferRecord>,
    /// PathRef into the document (scanned PDF certificate).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub document: Option<PathRef>,
}

impl ShareCertificate {
    /// Whether the certificate is active (not cancelled).
    pub fn is_active(&self) -> bool {
        self.cancellation_date.is_none()
    }

    /// Current holder — the destination of the most recent transfer, or
    /// the original holder if no transfers have occurred.
    pub fn current_holder(&self) -> &PathRef {
        self.transfer_history
            .last()
            .map(|t| &t.to_holder)
            .unwrap_or(&self.holder_ref)
    }
}

/// Notarial certification record for the Gesellschafterliste.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct NotarialCert {
    pub notary_name: String,
    pub urkundenrolle_no: String,
    pub certified_date: IsoDate,
}

/// Registry-filing reference (Handelsregister for DE; equivalent for
/// other jurisdictions).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RegistryFilingRef {
    pub registry: String,
    pub reference_number: String,
    pub filed_date: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub document: Option<PathRef>,
}

/// One register entry per holder per stock class.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RegisterEntry {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stakeholder", "shareholder"])))]
    pub holder: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub stock_class: PathRef,
    pub quantity: i64,
    /// Serial-number ranges for AG / C-Corp certificates (where
    /// applicable; absent for GmbH).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub serial_numbers: Vec<String>,
    pub acquired_date: IsoDate,
    /// PathRef into the originating EquityTransaction.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["equity-transaction"])))]
    pub acquired_via: PathRef,
}

/// Share register / Gesellschafterliste record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ShareRegister {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Snapshot date.
    pub as_of: IsoDate,
    pub entries: Vec<RegisterEntry>,
    /// Filing at the commercial register (Handelsregister
    /// Gesellschafterliste for DE GmbH).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filed_with_registry: Option<RegistryFilingRef>,
    /// Notarial attestation per § 40 Abs. 2 GmbHG.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notarial_certification: Option<NotarialCert>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl ShareRegister {
    /// Total shares across all entries.
    pub fn total_shares(&self) -> i64 {
        self.entries.iter().map(|e| e.quantity).sum()
    }

    /// Number of distinct holders.
    pub fn distinct_holders(&self) -> usize {
        let mut holders: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for e in &self.entries {
            holders.insert(e.holder.0.as_str());
        }
        holders.len()
    }

    /// Whether the register has been filed at the commercial registry.
    pub fn is_filed(&self) -> bool {
        self.filed_with_registry.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_certificate_roundtrip_and_current_holder() {
        let cert = ShareCertificate {
            id: PathRef("entity/equity/certificates/c-001".into()),
            entity: PathRef("entity/sample-llc".into()),
            certificate_no: "C-001".into(),
            stock_class_ref: PathRef("entity/equity/stock-classes/common".into()),
            holder_ref: PathRef("entity/equity/stakeholders/founder".into()),
            quantity: 4_000_000,
            issue_date: IsoDate("2027-01-01".into()),
            cancellation_date: None,
            restrictions: vec!["Rule 144 holding period".into()],
            legend_text: Some(
                "THE SECURITIES REPRESENTED BY THIS CERTIFICATE HAVE NOT BEEN REGISTERED...".into(),
            ),
            transfer_history: vec![TransferRecord {
                from_holder: PathRef("entity/equity/stakeholders/founder".into()),
                to_holder: PathRef("entity/equity/stakeholders/trust-vehicle".into()),
                transfer_date: IsoDate("2028-03-15".into()),
                equity_transaction: PathRef("entity/equity/transactions/sample-llc-042".into()),
                note: None,
            }],
            document: None,
        };
        assert!(cert.is_active());
        assert_eq!(
            cert.current_holder().0,
            "entity/equity/stakeholders/trust-vehicle"
        );
        let json = serde_json::to_string(&cert).unwrap();
        let parsed: ShareCertificate = serde_json::from_str(&json).unwrap();
        assert_eq!(cert, parsed);
    }

    #[test]
    fn share_certificate_is_active_false_when_cancelled() {
        let cert = ShareCertificate {
            id: PathRef("entity/equity/certificates/c-002".into()),
            entity: PathRef("entity/sample-llc".into()),
            certificate_no: "C-002".into(),
            stock_class_ref: PathRef("entity/equity/stock-classes/common".into()),
            holder_ref: PathRef("entity/equity/stakeholders/founder".into()),
            quantity: 1_000_000,
            issue_date: IsoDate("2027-01-01".into()),
            cancellation_date: Some(IsoDate("2028-03-15".into())),
            restrictions: vec![],
            legend_text: None,
            transfer_history: vec![],
            document: None,
        };
        assert!(!cert.is_active());
    }

    #[test]
    fn share_register_roundtrip_and_totals() {
        let reg = ShareRegister {
            id: PathRef("entity/equity/share-register/sample-entity".into()),
            entity: PathRef("entity/sample-entity".into()),
            as_of: IsoDate("2026-05-25".into()),
            entries: vec![RegisterEntry {
                holder: PathRef("entity/equity/stakeholders/sample-entity".into()),
                stock_class: PathRef(
                    "entity/equity/stock-classes/sample-entity-stammkapital".into(),
                ),
                quantity: 25_000,
                serial_numbers: vec![],
                acquired_date: IsoDate("2026-05-25".into()),
                acquired_via: PathRef("entity/equity/transactions/sample-entity-001".into()),
            }],
            filed_with_registry: Some(RegistryFilingRef {
                registry: "Amtsgericht Berlin Charlottenburg, Handelsregister".into(),
                reference_number: "HRB 999999".into(),
                filed_date: IsoDate("2026-05-30".into()),
                document: None,
            }),
            notarial_certification: Some(NotarialCert {
                notary_name: "Example Notary".into(),
                urkundenrolle_no: "UR-2026-1234".into(),
                certified_date: IsoDate("2026-05-26".into()),
            }),
            note: None,
        };
        assert_eq!(reg.total_shares(), 25_000);
        assert_eq!(reg.distinct_holders(), 1);
        assert!(reg.is_filed());
        let json = serde_json::to_string(&reg).unwrap();
        let parsed: ShareRegister = serde_json::from_str(&json).unwrap();
        assert_eq!(reg, parsed);
    }

    #[test]
    fn distinct_holders_handles_multiple() {
        let reg = ShareRegister {
            id: PathRef("entity/equity/share-register/x".into()),
            entity: PathRef("entity/x".into()),
            as_of: IsoDate("2027-01-01".into()),
            entries: vec![
                RegisterEntry {
                    holder: PathRef("entity/equity/stakeholders/a".into()),
                    stock_class: PathRef("entity/equity/stock-classes/common".into()),
                    quantity: 100,
                    serial_numbers: vec![],
                    acquired_date: IsoDate("2027-01-01".into()),
                    acquired_via: PathRef("entity/equity/transactions/x-001".into()),
                },
                RegisterEntry {
                    holder: PathRef("entity/equity/stakeholders/b".into()),
                    stock_class: PathRef("entity/equity/stock-classes/common".into()),
                    quantity: 200,
                    serial_numbers: vec![],
                    acquired_date: IsoDate("2027-01-01".into()),
                    acquired_via: PathRef("entity/equity/transactions/x-002".into()),
                },
                RegisterEntry {
                    holder: PathRef("entity/equity/stakeholders/a".into()),
                    stock_class: PathRef("entity/equity/stock-classes/preferred".into()),
                    quantity: 50,
                    serial_numbers: vec![],
                    acquired_date: IsoDate("2027-02-01".into()),
                    acquired_via: PathRef("entity/equity/transactions/x-003".into()),
                },
            ],
            filed_with_registry: None,
            notarial_certification: None,
            note: None,
        };
        assert_eq!(reg.total_shares(), 350);
        assert_eq!(reg.distinct_holders(), 2);
        assert!(!reg.is_filed());
    }
}
