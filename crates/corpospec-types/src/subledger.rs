//! AR / AP / Cash sub-ledgers
//!
//! - `InvoiceIssued` (AR) — customer invoices with per-line VAT and
//!   ASC 606 / IFRS 15 performance-obligation refs.
//! - `InvoiceReceived` (AP) — vendor invoices with input-VAT
//!   deductibility flags.
//! - `BankTransaction` (Cash) — bank-feed-imported transactions with
//!   reconciliation status and SEPA/ISO 20022 references.
//!
//! Each sub-ledger posts summary entries into the GL via the
//! `journal_entries[]` PathRef cross-references.

use serde::{Deserialize, Serialize};

use crate::common::*;

// ---------------------------------------------------------------------------
// Common — invoice / payment / dunning enums + line + payment-application
// ---------------------------------------------------------------------------

/// AR invoice status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum InvoiceStatus {
    Draft,
    Issued,
    PartiallyPaid,
    Paid,
    Overdue,
    WrittenOff,
    CreditNoted,
}

/// IFRS 15 / ASC 606 revenue-recognition pattern for an invoice line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum InvoiceRecognitionPattern {
    /// Revenue recognised at a point in time (transfer of control).
    PointInTime,
    /// Revenue recognised over time (subscription, service contract).
    OverTime,
}

/// AR dunning stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DunningStage {
    None,
    Friendly,
    Firm,
    Collection,
    Legal,
}

/// Payment method on an outbound AP invoice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PaymentMethod {
    Sepa,
    Swift,
    Card,
    Cash,
    DirectDebit,
    Other,
}

/// Withholding-tax declaration on an AP line (US 1099 / DE Bauabzug).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct WithholdingTaxDecl {
    /// E.g. `"us_1099_nec"`, `"de_bauabzug_15"`, `"uk_cis_20"`.
    pub kind: String,
    pub rate_pct: f64,
    pub amount: f64,
}

/// One invoice line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InvoiceLine {
    pub description: String,
    pub quantity: f64,
    pub unit_price: f64,
    /// VAT rate (e.g. 0.19 for DE standard, 0.07 for DE reduced).
    pub vat_rate: f64,
    pub vat_amount: f64,
    /// Line total before VAT.
    pub total_net: f64,
    /// IFRS 15 / ASC 606 performance-obligation PathRef (BDR 0078).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub performance_obligation: Option<PathRef>,
    /// Revenue-recognition pattern for this line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recognition_pattern: Option<InvoiceRecognitionPattern>,
    /// CoA revenue account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["coa"])))]
    pub gl_account_revenue: Option<PathRef>,
    /// CoA VAT account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["coa"])))]
    pub gl_account_vat: Option<PathRef>,
    /// PathRef into BDR 0065 Product when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
    /// PathRef into BDR 0065 OperatingSegment when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["operating-segment"])))]
    pub segment: Option<PathRef>,
}

/// Application of a bank transaction to invoice settlement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PaymentApplication {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bank-transaction"])))]
    pub bank_transaction: PathRef,
    pub amount: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx_rate: Option<f64>,
}

// ---------------------------------------------------------------------------
// AR invoice
// ---------------------------------------------------------------------------

/// AR invoice issued to a customer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InvoiceIssued {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["customer"])))]
    pub customer: PathRef,
    /// Unique per entity per §14 UStG.
    pub invoice_number: String,
    pub issued_at: IsoDate,
    pub due_at: IsoDate,
    pub currency: IsoCurrency,
    pub lines: Vec<InvoiceLine>,
    pub total_net: f64,
    pub total_vat: f64,
    pub total_gross: f64,
    /// E.g. `"30 days net"`, `"due on receipt"`.
    pub payment_terms: String,
    pub status: InvoiceStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub payments: Vec<PaymentApplication>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub journal_entries: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dunning_stage: Option<DunningStage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub document: Option<PathRef>,
}

impl InvoiceIssued {
    /// Sum of applied payments.
    pub fn total_paid(&self) -> f64 {
        self.payments.iter().map(|p| p.amount).sum()
    }

    /// Outstanding balance (gross minus payments).
    pub fn outstanding(&self) -> f64 {
        self.total_gross - self.total_paid()
    }

    /// Whether the invoice is fully settled within 0.01 tolerance.
    pub fn is_settled(&self) -> bool {
        self.outstanding().abs() < 0.01
    }

    /// Whether the invoice lines sum reconciles to the stated totals.
    pub fn lines_reconcile(&self) -> bool {
        let net: f64 = self.lines.iter().map(|l| l.total_net).sum();
        let vat: f64 = self.lines.iter().map(|l| l.vat_amount).sum();
        (net - self.total_net).abs() < 0.01
            && (vat - self.total_vat).abs() < 0.01
            && (net + vat - self.total_gross).abs() < 0.01
    }
}

// ---------------------------------------------------------------------------
// AP invoice
// ---------------------------------------------------------------------------

/// AP invoice received from a vendor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InvoiceReceived {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor"])))]
    pub vendor: PathRef,
    /// Vendor's invoice number (recorded as-given).
    pub supplier_invoice_number: String,
    pub received_at: IsoDate,
    pub due_at: IsoDate,
    pub currency: IsoCurrency,
    pub lines: Vec<InvoiceLine>,
    pub total_net: f64,
    pub total_vat: f64,
    pub total_gross: f64,
    pub payment_terms: String,
    pub status: InvoiceStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub payments: Vec<PaymentApplication>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub journal_entries: Vec<PathRef>,
    /// Whether the input VAT on this invoice is deductible (DE
    /// Vorsteuerabzug per §15 UStG).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vat_deductible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withholding_tax: Option<WithholdingTaxDecl>,
    /// US 1099 reportability flag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "is_1099_reportable")]
    pub is_1099_reportable: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_method: Option<PaymentMethod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub document: Option<PathRef>,
}

impl InvoiceReceived {
    pub fn total_paid(&self) -> f64 {
        self.payments.iter().map(|p| p.amount).sum()
    }
    pub fn outstanding(&self) -> f64 {
        self.total_gross - self.total_paid()
    }
    pub fn is_settled(&self) -> bool {
        self.outstanding().abs() < 0.01
    }
}

// ---------------------------------------------------------------------------
// Bank transaction
// ---------------------------------------------------------------------------

/// Where the bank transaction came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ImportSource {
    Manual,
    Csv,
    /// HBCI / FinTS protocol (DE).
    Hbci,
    /// EBICS (corporate banking standard).
    Ebics,
    Finapi,
    Gocardless,
    Stripe,
    BankApi,
}

/// Reconciliation status of a bank transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BankReconcStatus {
    Unreconciled,
    PartiallyReconciled,
    Reconciled,
    Disputed,
}

/// One bank-statement line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BankTransaction {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bank-account"])))]
    pub bank_account: PathRef,
    /// Key of the referenced registry account. Legacy imports can omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(length(min = 1, max = 128)))]
    pub account_key: Option<String>,
    /// When the bank posted the transaction.
    pub booking_date: IsoDate,
    /// When the transaction cleared.
    pub value_date: IsoDate,
    /// Signed amount (positive = inflow, negative = outflow).
    pub amount: f64,
    pub currency: IsoCurrency,
    /// PathRef into the counterparty's `legal/parties/<slug>` when
    /// identifiable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person", "vendor", "customer"])))]
    pub counterparty: Option<PathRef>,
    /// SEPA reference (EREF / KREF / SVWZ / Mandate ID).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    pub description: String,
    /// Invoice / journal PathRefs this transaction matches against.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["invoice-issued", "invoice-received", "journal"])))]
    pub reconciled_to: Vec<PathRef>,
    pub import_source: ImportSource,
    /// Bank-statement identifier (required for HBCI / EBICS imports).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_statement_id: Option<String>,
    pub reconciliation_status: BankReconcStatus,
}

impl BankTransaction {
    /// Whether the transaction is an inflow.
    pub fn is_inflow(&self) -> bool {
        self.amount > 0.0
    }

    /// Whether the transaction is an outflow.
    pub fn is_outflow(&self) -> bool {
        self.amount < 0.0
    }

    /// Whether the transaction is fully matched.
    pub fn is_reconciled(&self) -> bool {
        self.reconciliation_status == BankReconcStatus::Reconciled && !self.reconciled_to.is_empty()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_line() -> InvoiceLine {
        InvoiceLine {
            description: "Annual subscription".into(),
            quantity: 1.0,
            unit_price: 1200.0,
            vat_rate: 0.19,
            vat_amount: 228.0,
            total_net: 1200.0,
            performance_obligation: None,
            recognition_pattern: Some(InvoiceRecognitionPattern::OverTime),
            gl_account_revenue: None,
            gl_account_vat: None,
            product: None,
            segment: None,
        }
    }

    #[test]
    fn invoice_issued_lines_reconcile() {
        let inv = InvoiceIssued {
            id: PathRef("financials/ar/2026/INV-001".into()),
            entity: PathRef("entity/sample-entity".into()),
            customer: PathRef("legal/parties/sample-corp".into()),
            invoice_number: "INV-001".into(),
            issued_at: IsoDate("2026-07-15".into()),
            due_at: IsoDate("2026-08-14".into()),
            currency: IsoCurrency("EUR".into()),
            lines: vec![sample_line()],
            total_net: 1200.0,
            total_vat: 228.0,
            total_gross: 1428.0,
            payment_terms: "30 days net".into(),
            status: InvoiceStatus::Issued,
            payments: vec![],
            journal_entries: vec![],
            dunning_stage: None,
            document: None,
        };
        assert!(inv.lines_reconcile());
        assert_eq!(inv.outstanding(), 1428.0);
        assert!(!inv.is_settled());
    }

    #[test]
    fn invoice_issued_settled_after_full_payment() {
        let mut inv = InvoiceIssued {
            id: PathRef("financials/ar/2026/INV-001".into()),
            entity: PathRef("entity/sample-entity".into()),
            customer: PathRef("legal/parties/sample-corp".into()),
            invoice_number: "INV-001".into(),
            issued_at: IsoDate("2026-07-15".into()),
            due_at: IsoDate("2026-08-14".into()),
            currency: IsoCurrency("EUR".into()),
            lines: vec![sample_line()],
            total_net: 1200.0,
            total_vat: 228.0,
            total_gross: 1428.0,
            payment_terms: "30 days net".into(),
            status: InvoiceStatus::Paid,
            payments: vec![PaymentApplication {
                bank_transaction: PathRef("financials/cash/demo-eur/2026/08/0042".into()),
                amount: 1428.0,
                fx_rate: None,
            }],
            journal_entries: vec![],
            dunning_stage: None,
            document: None,
        };
        assert!(inv.is_settled());
        inv.payments[0].amount = 1000.0;
        assert!(!inv.is_settled());
    }

    #[test]
    fn bank_transaction_roundtrip_and_flow() {
        let tx = BankTransaction {
            id: PathRef("financials/cash/demo-eur/2026/05/0001".into()),
            account_key: None,
            bank_account: PathRef("integrations/assets/demo-eur-account".into()),
            booking_date: IsoDate("2026-05-25".into()),
            value_date: IsoDate("2026-05-25".into()),
            amount: -480.0,
            currency: IsoCurrency("EUR".into()),
            counterparty: Some(PathRef("legal/parties/notary-musterstadt".into())),
            reference: Some("EREF-NN7891".into()),
            description: "Notary fee".into(),
            reconciled_to: vec![PathRef(
                "financials/journal/sample-entity/2026-05-25-001".into(),
            )],
            import_source: ImportSource::Hbci,
            bank_statement_id: Some("STMT-2026-05".into()),
            reconciliation_status: BankReconcStatus::Reconciled,
        };
        assert!(tx.is_outflow());
        assert!(!tx.is_inflow());
        assert!(tx.is_reconciled());
        let json = serde_json::to_string(&tx).unwrap();
        let parsed: BankTransaction = serde_json::from_str(&json).unwrap();
        assert_eq!(tx, parsed);
    }
}
