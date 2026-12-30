//! Equity transactions and their effect on the capitalization table.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// The 23-variant taxonomy of cap-table mutations. Wire names align with
/// OCF v1.2 `objects.transactions[].object_type` where they map directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EquityTxType {
    // Stock events
    StockIssuance,
    StockTransfer,
    StockCancellation,
    StockRepurchase,
    /// Preferred → common at exit / conversion event.
    StockClassConversion,
    StockSplit,
    StockReclassification,

    // Option events
    OptionGrant,
    /// Per-period vesting event or computed snapshot.
    OptionVesting,
    OptionExercise,
    OptionCancellation,
    OptionExpiration,
    OptionForfeiture,

    // Warrant events
    WarrantIssuance,
    WarrantExercise,
    WarrantCancellation,
    WarrantExpiration,

    // Convertible events
    ConvertibleIssuance,
    ConvertibleConversion,
    ConvertibleCancellation,
    /// Debt-flavoured convertibles can be repaid pre-conversion (rare).
    ConvertibleRepayment,

    // Plan-pool events
    PlanPoolIncrease,
    PlanPoolDecrease,
    /// Cancelled grants return to pool.
    PlanPoolReturn,

    // Adjustments
    AntiDilutionAdjustment,
}

impl EquityTxType {
    /// Whether this event affects the share registry (creates / cancels /
    /// transfers actual shares).
    pub fn affects_share_registry(&self) -> bool {
        matches!(
            self,
            Self::StockIssuance
                | Self::StockTransfer
                | Self::StockCancellation
                | Self::StockRepurchase
                | Self::StockClassConversion
                | Self::StockSplit
                | Self::StockReclassification
                | Self::OptionExercise
                | Self::WarrantExercise
                | Self::ConvertibleConversion
        )
    }

    /// Whether this event is option-domain.
    pub fn is_option_event(&self) -> bool {
        matches!(
            self,
            Self::OptionGrant
                | Self::OptionVesting
                | Self::OptionExercise
                | Self::OptionCancellation
                | Self::OptionExpiration
                | Self::OptionForfeiture
        )
    }

    /// Whether this event is convertible-domain.
    pub fn is_convertible_event(&self) -> bool {
        matches!(
            self,
            Self::ConvertibleIssuance
                | Self::ConvertibleConversion
                | Self::ConvertibleCancellation
                | Self::ConvertibleRepayment
        )
    }
}

/// Lifecycle status of a posted transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EquityTxStatus {
    Draft,
    Posted,
    Reversed,
}

/// An append-only cap-table mutation event.
///
/// File layout:
/// `.corpospec/entity/equity/transactions/<YYYY>/<MM>/<entity>-<seq>.yaml`.
/// Never overwrite once `status: posted`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EquityTransaction {
    /// PathRef identifier, conventionally
    /// `entity/equity/transactions/<entity>-<seq>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Issuing entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Type of event.
    pub tx_type: EquityTxType,
    /// Resolution / signing date.
    pub tx_date: IsoDate,
    /// Legal-effective date (Handelsregister entry for share issuance,
    /// plan-effective date for grants).
    pub effective_date: IsoDate,
    /// PathRef into the holder / counterparty for stakeholder-bound
    /// events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stakeholder", "shareholder"])))]
    pub stakeholder_ref: Option<PathRef>,
    /// Source stakeholder for transfer events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stakeholder", "shareholder"])))]
    pub from_stakeholder: Option<PathRef>,
    /// Destination stakeholder for transfer events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stakeholder", "shareholder"])))]
    pub to_stakeholder: Option<PathRef>,
    /// PathRef into the StockClass for stock issuance / transfer /
    /// cancellation events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub stock_class_ref: Option<PathRef>,
    /// PathRef into a ConvertibleInstrumentDocument or warrant for
    /// convertible / warrant events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["convertible-instrument-doc"])))]
    pub instrument_ref: Option<PathRef>,
    /// PathRef into an OptionPlan for option events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["option-plan"])))]
    pub option_plan_ref: Option<PathRef>,
    /// Number of shares / options / warrants. Decimal allowed for
    /// fractional shares (LP units).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<f64>,
    /// Price per share.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_per_share: Option<MonetaryAmount>,
    /// Total consideration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_consideration: Option<MonetaryAmount>,
    /// Certificate number (US C-Corp / DE AG).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certificate_no: Option<String>,
    /// Per-share cost basis for tax purposes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_basis: Option<MonetaryAmount>,
    /// US-specific 83(b) election flag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_election_83b: Option<bool>,
    /// DE-specific §19a EStG election flag (employee-equity deferred
    /// taxation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eg_19a_election: Option<bool>,
    /// PathRef into the parent Round record when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["round"])))]
    pub related_round: Option<PathRef>,
    /// PathRef into the governing Gesellschafterbeschluss / shareholder
    /// resolution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["resolution"])))]
    pub governing_resolution: Option<PathRef>,
    /// PathRef into the legal contract / SPA / option-grant agreement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub source_document: Option<PathRef>,
    /// PathRef into the BDR 0066 JournalEntry that booked the cash
    /// /equity impact — links cap-table events to the general ledger.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub journal_entry: Option<PathRef>,
    /// SHA-256 of canonicalised payload (excluding this field).
    pub content_hash: String,
    /// Git commit SHA captured by pre-commit hook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_commit_sha: Option<String>,
    /// PathRef into the person who posted.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub posted_by: PathRef,
    /// Status.
    pub status: EquityTxStatus,
    /// When this event reverses a prior one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["equity-transaction"])))]
    pub reversal_of: Option<PathRef>,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl EquityTransaction {
    /// Whether the transaction is in a posted-immutable state.
    pub fn is_immutable(&self) -> bool {
        matches!(
            self.status,
            EquityTxStatus::Posted | EquityTxStatus::Reversed
        )
    }

    /// Whether the transaction is a stock issuance (most common event
    /// for cap-table state initialisation).
    pub fn is_stock_issuance(&self) -> bool {
        self.tx_type == EquityTxType::StockIssuance
    }

    /// Whether required conditional fields are populated for this
    /// `tx_type`. Returns true when invariants hold; false flags a
    /// validator error.
    pub fn required_fields_satisfied(&self) -> bool {
        use EquityTxType::*;
        match self.tx_type {
            StockIssuance => {
                self.stakeholder_ref.is_some()
                    && self.stock_class_ref.is_some()
                    && self.quantity.is_some()
            }
            StockTransfer => {
                self.from_stakeholder.is_some()
                    && self.to_stakeholder.is_some()
                    && self.stock_class_ref.is_some()
                    && self.quantity.is_some()
            }
            StockCancellation | StockRepurchase => {
                self.stakeholder_ref.is_some()
                    && self.stock_class_ref.is_some()
                    && self.quantity.is_some()
            }
            OptionGrant | OptionVesting | OptionExercise | OptionCancellation
            | OptionExpiration | OptionForfeiture => {
                self.option_plan_ref.is_some() && self.stakeholder_ref.is_some()
            }
            WarrantIssuance | WarrantExercise | WarrantCancellation | WarrantExpiration => {
                self.instrument_ref.is_some() && self.stakeholder_ref.is_some()
            }
            ConvertibleIssuance
            | ConvertibleConversion
            | ConvertibleCancellation
            | ConvertibleRepayment => self.instrument_ref.is_some(),
            PlanPoolIncrease | PlanPoolDecrease | PlanPoolReturn => {
                self.option_plan_ref.is_some() && self.quantity.is_some()
            }
            StockClassConversion | StockSplit | StockReclassification | AntiDilutionAdjustment => {
                self.stock_class_ref.is_some()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_issuance() -> EquityTransaction {
        EquityTransaction {
            id: PathRef("entity/equity/transactions/sample-entity-001".into()),
            entity: PathRef("entity/sample-entity".into()),
            tx_type: EquityTxType::StockIssuance,
            tx_date: IsoDate("2026-05-25".into()),
            effective_date: IsoDate("2026-05-25".into()),
            stakeholder_ref: Some(PathRef("entity/equity/stakeholders/sample-entity".into())),
            from_stakeholder: None,
            to_stakeholder: None,
            stock_class_ref: Some(PathRef(
                "entity/equity/stock-classes/sample-entity-stammkapital".into(),
            )),
            instrument_ref: None,
            option_plan_ref: None,
            quantity: Some(25_000.0),
            price_per_share: Some(MonetaryAmount {
                amount: 1.0,
                currency: IsoCurrency("EUR".into()),
            }),
            total_consideration: Some(MonetaryAmount {
                amount: 25_000.0,
                currency: IsoCurrency("EUR".into()),
            }),
            certificate_no: None,
            cost_basis: None,
            tax_election_83b: None,
            eg_19a_election: None,
            related_round: Some(PathRef("entity/equity/rounds/formation".into())),
            governing_resolution: Some(PathRef(
                "governance/resolutions/2026-05-25-demo-formation".into(),
            )),
            source_document: Some(PathRef("legal/contracts/demo-gesellschaftsvertrag".into())),
            journal_entry: Some(PathRef(
                "financials/journal/sample-entity/2026-05-25-002".into(),
            )),
            content_hash: "sha256:abc123".into(),
            git_commit_sha: None,
            posted_by: PathRef("people/team/member".into()),
            status: EquityTxStatus::Posted,
            reversal_of: None,
            note: None,
        }
    }

    #[test]
    fn affects_share_registry_partition() {
        assert!(EquityTxType::StockIssuance.affects_share_registry());
        assert!(EquityTxType::OptionExercise.affects_share_registry());
        assert!(EquityTxType::ConvertibleConversion.affects_share_registry());
        assert!(!EquityTxType::OptionGrant.affects_share_registry());
        assert!(!EquityTxType::PlanPoolIncrease.affects_share_registry());
    }

    #[test]
    fn is_option_event_partition() {
        assert!(EquityTxType::OptionGrant.is_option_event());
        assert!(EquityTxType::OptionVesting.is_option_event());
        assert!(EquityTxType::OptionExercise.is_option_event());
        assert!(!EquityTxType::StockIssuance.is_option_event());
        assert!(!EquityTxType::WarrantExercise.is_option_event());
    }

    #[test]
    fn is_convertible_event_partition() {
        assert!(EquityTxType::ConvertibleIssuance.is_convertible_event());
        assert!(EquityTxType::ConvertibleConversion.is_convertible_event());
        assert!(EquityTxType::ConvertibleRepayment.is_convertible_event());
        assert!(!EquityTxType::WarrantIssuance.is_convertible_event());
    }

    #[test]
    fn is_immutable_for_posted_and_reversed() {
        let mut tx = sample_issuance();
        assert!(tx.is_immutable());
        tx.status = EquityTxStatus::Draft;
        assert!(!tx.is_immutable());
        tx.status = EquityTxStatus::Reversed;
        assert!(tx.is_immutable());
    }

    #[test]
    fn required_fields_satisfied_for_well_formed_issuance() {
        let tx = sample_issuance();
        assert!(tx.required_fields_satisfied());
    }

    #[test]
    fn required_fields_unsatisfied_when_stakeholder_missing() {
        let mut tx = sample_issuance();
        tx.stakeholder_ref = None;
        assert!(!tx.required_fields_satisfied());
    }

    #[test]
    fn required_fields_for_transfer_needs_both_sides() {
        let mut tx = sample_issuance();
        tx.tx_type = EquityTxType::StockTransfer;
        tx.stakeholder_ref = None;
        tx.from_stakeholder = Some(PathRef("entity/equity/stakeholders/a".into()));
        tx.to_stakeholder = Some(PathRef("entity/equity/stakeholders/b".into()));
        assert!(tx.required_fields_satisfied());

        tx.to_stakeholder = None;
        assert!(!tx.required_fields_satisfied());
    }

    #[test]
    fn required_fields_for_pool_pool_change() {
        let mut tx = sample_issuance();
        tx.tx_type = EquityTxType::PlanPoolIncrease;
        tx.stakeholder_ref = None;
        tx.stock_class_ref = None;
        tx.option_plan_ref = Some(PathRef("entity/equity/option-plans/vsop-2026".into()));
        tx.quantity = Some(10_000.0);
        assert!(tx.required_fields_satisfied());
    }

    #[test]
    fn required_fields_for_convertible_issuance() {
        let mut tx = sample_issuance();
        tx.tx_type = EquityTxType::ConvertibleIssuance;
        tx.stakeholder_ref = None;
        tx.stock_class_ref = None;
        tx.instrument_ref = Some(PathRef(
            "entity/equity/convertibles/wandeldarlehen-2026".into(),
        ));
        assert!(tx.required_fields_satisfied());
    }
}
