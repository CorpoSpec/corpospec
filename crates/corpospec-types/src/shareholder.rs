//! Shareholder record
//!
//! Distinct from `share_register.rs` (the legal Gesellschafterliste §40
//! GmbHG / register of members) and `cap_table.rs` (transaction-driven
//! snapshot). Captures the shareholder *party*: classification, board
//! representation, contractual rights, governance posture. Multiple
//! shareholders can hold the same share class. UBO / Transparency-
//! Register cross-references via `ubo.rs`. Schedule 13G / 13D filings
//! (US >5%) and §33 WpHG / §34 Stimmrechtsmitteilung (DE listed) ride
//! on this record.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Shareholder party kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ShareholderKind {
    Founder,
    Employee,
    Advisor,
    /// Friends & family round investor.
    FriendsAndFamily,
    /// Angel investor.
    Angel,
    /// Institutional VC fund.
    VentureCapital,
    /// Private equity / growth fund.
    PrivateEquity,
    /// Strategic corporate investor / CVC.
    Strategic,
    /// Family office.
    FamilyOffice,
    /// Government / public-grant body.
    Government,
    /// Treasury-stock holder (the issuing entity itself).
    Treasury,
    /// Holding-company / SPV intermediary.
    HoldingCompany,
    /// Retail / unidentified public shareholder.
    Public,
    /// Trust.
    Trust,
    /// Foundation / charity.
    Foundation,
    Other,
}

/// Board / observer-seat representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BoardRepresentation {
    None,
    /// Voting board seat (Aufsichtsrat / Beirat / Board).
    BoardSeat,
    /// Observer seat (no vote).
    ObserverSeat,
    /// Board chair.
    BoardChair,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ShareholderStatus {
    /// Active / current.
    Active,
    /// Fully exited (no remaining shares).
    Exited,
    /// In escrow (e.g. founder shares vesting / lock-up).
    Escrow,
    /// Sanctioned (rights frozen).
    Sanctioned,
}

/// Per-class holding line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ShareholderHolding {
    /// PathRef to share class (entity/share_classes/<slug>).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub share_class: PathRef,
    /// Number of shares / units (issued + vested).
    pub units: f64,
    /// Voting units (1:1 for common; weighted for super-voting).
    pub voting_units: f64,
    /// Whether vesting applies.
    pub vesting: bool,
    /// PathRef to vesting schedule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["option-plan"])))]
    pub vesting_schedule: Option<PathRef>,
    /// Acquisition cost basis (currency-of-issue).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_basis: Option<f64>,
}

/// Shareholder record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Shareholder {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// PathRef to the entity whose equity is held.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// PathRef to the party (person or other entity).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub party: PathRef,
    pub kind: ShareholderKind,
    pub status: ShareholderStatus,
    pub holdings: Vec<ShareholderHolding>,
    /// Total voting pct on a fully-diluted basis.
    pub fully_diluted_voting_pct: f64,
    /// Total economic pct on a fully-diluted basis.
    pub fully_diluted_economic_pct: f64,
    pub board_representation: BoardRepresentation,
    /// PathRefs to consent / protective provisions held by this
    /// shareholder (e.g. veto rights).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class", "contract"])))]
    pub protective_provisions: Vec<PathRef>,
    /// Transfer-restriction summary (e.g. lock-up until 2027-01-01).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer_restriction_summary: Option<String>,
    /// PathRef to shareholder agreement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub shareholder_agreement_ref: Option<PathRef>,
    /// PathRef to UBO record (if applicable).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["ubo"])))]
    pub ubo_ref: Option<PathRef>,
    pub onboarded_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exited_at: Option<IsoDate>,
    pub confidentiality: Confidentiality,
}

impl Shareholder {
    /// Total units across all holdings.
    pub fn total_units(&self) -> f64 {
        self.holdings.iter().map(|h| h.units).sum()
    }

    /// Total voting units.
    pub fn total_voting_units(&self) -> f64 {
        self.holdings.iter().map(|h| h.voting_units).sum()
    }

    /// Whether the shareholder has any board representation.
    pub fn has_board_seat(&self) -> bool {
        !matches!(self.board_representation, BoardRepresentation::None)
    }

    /// Whether the holder triggers a US Schedule 13G / 13D filing
    /// threshold (>5% beneficial ownership of a registered class).
    pub fn schedule_13_threshold_crossed(&self) -> bool {
        self.fully_diluted_voting_pct > 5.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_shareholder() -> Shareholder {
        Shareholder {
            id: PathRef("entity/shareholders/member".into()),
            entity: PathRef("entity/sample-entity".into()),
            party: PathRef("people/team/member".into()),
            kind: ShareholderKind::Founder,
            status: ShareholderStatus::Active,
            holdings: vec![ShareholderHolding {
                share_class: PathRef("entity/share_classes/common".into()),
                units: 15_000.0,
                voting_units: 15_000.0,
                vesting: true,
                vesting_schedule: Some(PathRef("entity/vesting/founder-4y-1y-cliff".into())),
                cost_basis: Some(0.01),
            }],
            fully_diluted_voting_pct: 65.0,
            fully_diluted_economic_pct: 62.5,
            board_representation: BoardRepresentation::BoardChair,
            protective_provisions: vec![PathRef("entity/share_classes/founder-veto".into())],
            transfer_restriction_summary: Some(
                "Lock-up until exit; ROFR to existing shareholders.".into(),
            ),
            shareholder_agreement_ref: Some(PathRef(
                "legal/contracts/shareholder-agreement-2026".into(),
            )),
            ubo_ref: Some(PathRef("entity/ubo/member".into())),
            onboarded_at: IsoDate("2025-01-01".into()),
            exited_at: None,
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn total_units_sums_holdings() {
        let s = sample_shareholder();
        assert!((s.total_units() - 15_000.0).abs() < 1e-9);
    }

    #[test]
    fn has_board_seat_true_when_chair() {
        let s = sample_shareholder();
        assert!(s.has_board_seat());
    }

    #[test]
    fn schedule_13_threshold_crossed_when_over_5pct() {
        let s = sample_shareholder();
        assert!(s.schedule_13_threshold_crossed());
    }

    #[test]
    fn schedule_13_threshold_not_crossed_when_under_5pct() {
        let mut s = sample_shareholder();
        s.fully_diluted_voting_pct = 4.5;
        assert!(!s.schedule_13_threshold_crossed());
    }
}
