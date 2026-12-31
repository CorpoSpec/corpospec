//! The SDK and the installed command should tell the same story.
use corpospec_report::meetings::{Comparison, Report};
use std::{path::PathBuf, process::Command};

fn examples() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
        PathBuf::from,
    )
}

#[test]
fn public_registers_cover_open_work_and_missing_weights_without_exposing_sources() {
    let root = examples();
    let mut total = [0; 5];
    for (name, count, open, completed, pass) in [
        ("acme", 1, 0, 3, true),
        ("creator-acme", 0, 0, 0, false),
        ("fieldwork", 1, 2, 0, false),
        ("forge", 1, 1, 0, false),
        ("relay", 1, 0, 1, true),
        ("roastery", 2, 1, 0, false),
        ("studio", 1, 3, 0, false),
        ("swim", 2, 0, 2, true),
    ] {
        let r = Report::review(&root, name, "2026-12-31", None).unwrap();
        assert_eq!(r.meetings.len(), count, "{name}");
        assert_eq!(
            (r.actions.open, r.actions.completed),
            (open, completed),
            "{name}"
        );
        assert_eq!(r.actions.overdue, open);
        assert_eq!(r.enforce().is_ok(), pass, "{name}");
        for m in &r.meetings {
            total[0] += 1;
            total[1] += m.attendance.listed;
            total[2] += m.motions.len();
            total[3] += m.actions.len();
            total[4] += m
                .motions
                .iter()
                .filter(|v| v.comparison == Comparison::UnknownWeights)
                .count();
        }
        let output = Command::new(env!("CARGO_BIN_EXE_corpospec-report"))
            .arg("meetings")
            .arg(&root)
            .args([
                "--corpospec-dir",
                name,
                "--as-of",
                "2026-12-31",
                "--check",
                "--json",
            ])
            .output()
            .unwrap();
        assert_eq!(output.status.success(), pass);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap(),
            serde_json::to_value(&r).unwrap()
        );
        for text in [
            r.text(),
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        ] {
            for private in [
                "people/",
                "knowledge/",
                "entity/",
                "governance/",
                "guardian",
                "Ella",
                "Foster",
                "DPA",
                "G17",
                "@",
            ] {
                assert!(!text.contains(private), "{name} revealed source values");
            }
        }
    }
    assert_eq!(total, [9, 28, 10, 13, 8]);
}

#[test]
fn entity_selection_and_approval_do_not_assume_authority_or_future_work() {
    let review = |date, entity| Report::review(&examples(), "acme", date, Some(entity)).unwrap();
    let empty = review("2026-04-28", "entity/company");
    assert!(empty.meetings.is_empty() && empty.enforce().is_err());
    let other = review("2026-05-04", "entity/company-eu-gmbh");
    assert!(other.meetings.is_empty() && !other.passed);
    let first = review("2026-04-29", "entity/acme-corp");
    assert_eq!(first.actions.open, 3);
    assert_eq!(first.actions.completed, 0);
    assert!(first.meetings[0].minutes_approved_on.is_none());
    assert!(
        first.meetings[0]
            .actions
            .iter()
            .all(|a| a.completed_on.is_none() && !a.undated_completion)
    );
    assert!(!first.passed);
    let next = review("2026-04-30", "entity/company.yaml");
    assert!(next.passed);
    assert_eq!(next.actions.completed, 1);
    assert_eq!(next.actions.open, 2);
    assert_eq!(
        next.meetings[0].minutes_approved_on.unwrap().to_string(),
        "2026-04-30"
    );
    assert_eq!(
        next.meetings[0].motions[0].comparison,
        Comparison::UnknownWeights
    );
    assert_eq!(next.meetings[0].attendance.present_units, None);
    assert!(!next.text().contains("2026-05-01"));
    assert!(Report::review(&examples(), "acme", "2026-02-29", None).is_err());
    assert!(
        Report::review(
            &examples(),
            "acme",
            "2026-04-30",
            Some("people/team/example")
        )
        .is_err()
    );
}
