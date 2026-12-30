//! Integration smoke tests for corpospec-bridge.
//!
//! These tests exercise the public API as an external consumer. They
//! intentionally stay narrow: the goal is to catch accidental breakage
//! of the public surface during refactors, not to re-test behavior that
//! the inline unit tests already cover.

use std::fs;

use corpospec_bridge::{baseline_to_runway, baseline_to_simulation_params, scan_file_paths};
use corpospec_ontology::{BaselineSource, FinancialBaseline};

fn baseline_fixture() -> FinancialBaseline {
    FinancialBaseline {
        cash: 100_000.0,
        monthly_revenue: 5_000.0,
        monthly_expenses: 8_000.0,
        headcount: 3,
        source: BaselineSource::ModelOnly,
    }
}

#[test]
fn baseline_to_runway_exposes_expected_fields() {
    let projection = baseline_to_runway(&baseline_fixture());
    assert_eq!(projection.cash_position, 100_000.0);
    // burn = expenses - revenue = 8000 - 5000 = 3000
    assert_eq!(projection.monthly_burn, 3_000.0);
    assert_eq!(projection.revenue, 5_000.0);
    // Conservative defaults per doc comment.
    assert_eq!(projection.burn_trend, 0.0);
    assert_eq!(projection.revenue_growth_rate, 0.0);
}

#[test]
fn baseline_to_simulation_params_returns_tuple_in_documented_order() {
    let (cash, revenue, expenses, headcount) = baseline_to_simulation_params(&baseline_fixture());
    assert_eq!(cash, 100_000.0);
    assert_eq!(revenue, 5_000.0);
    assert_eq!(expenses, 8_000.0);
    assert_eq!(headcount, 3);
}

#[test]
fn scan_file_paths_returns_relative_paths_under_root() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let nested = root.path().join("governance");
    fs::create_dir_all(&nested)?;
    fs::write(root.path().join("manifest.yaml"), "version: 1\n")?;
    fs::write(nested.join("board.yaml"), "members: []\n")?;

    let paths = scan_file_paths(root.path())?;

    assert!(paths.iter().any(|p| p == "manifest.yaml"));
    assert!(paths.iter().any(|p| p == "governance/board.yaml"));
    // All returned paths must be relative (no leading slash, no absolute prefix).
    for path in &paths {
        assert!(
            !path.starts_with('/') && !path.contains(root.path().to_str().unwrap_or("")),
            "expected relative path, got: {path}"
        );
    }
    Ok(())
}

#[test]
fn scan_file_paths_empty_dir_returns_empty_vec() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let paths = scan_file_paths(root.path())?;
    assert!(paths.is_empty());
    Ok(())
}
