//! Check the actual bundled PDF, not merely the presence of a Typst accessor.
mod privacy;

use super::{copy_dir_recursive, run_generate};
use crate::{config::build_config, testenv::examples_root};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn companies() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(examples_root, PathBuf::from)
}

fn available() -> bool {
    Command::new("typst").arg("--version").output().is_ok()
        && Command::new("pdftotext").arg("-v").output().is_ok()
}

fn render(
    root: &Path,
    company: &str,
    profile: &str,
    sections: Option<&str>,
    period: Option<&str>,
) -> String {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("review.pdf");
    let config = build_config(profile, sections, None, period.map(str::to_owned)).unwrap();
    let templates = Path::new(env!("CARGO_MANIFEST_DIR")).join("template");
    run_generate(
        root,
        &file,
        Some(&templates),
        None,
        true,
        &config,
        Some(company),
    )
    .unwrap();
    let output = Command::new("pdftotext")
        .arg(file)
        .arg("-")
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn expect(text: &str, include: &[&str], exclude: &[&str]) {
    for needle in include {
        assert!(text.contains(needle), "missing {needle}");
    }
    for needle in exclude {
        assert!(!text.contains(needle), "unexpected {needle}");
    }
}

#[test]
fn rendered_registers_reach_the_data_room_only() {
    if !available() {
        return;
    }
    let root = companies();
    let room = render(&root, "acme", "data-room", None, None);
    let restricted = [
        "Workforce entry by employer",
        "Mandatory onboarding tasks",
        "Acme System Icons",
        "Acme Documentary",
        "jetbrains-mono-regular",
        "Review work on the move",
        "Browser theme support",
        "dark_mode_enabled",
        "Deutsch",
        "Splash color",
        "Privacy classification",
        "brand/voices/api",
        "SOC2-CC-001",
        "GDPR-DPA-001",
        "Berlin operations",
        "financials/trial-balances/2026-03",
        "financials/journal/2026-03/02-receipts",
        "appstoreconnect",
    ];
    let withheld = [
        "evidence/headcount/",
        "evidence/induction/",
        "A second engineer checked the restored row counts",
        "APP_STORE_CONNECT_API_KEY",
        "ops/ios/app-store-connect-api-key",
        "A1B2C3D4E5",
        "TEMPLATE_IMPORT_ENABLED",
        "vendor-dpa-tracker.yaml",
    ];
    expect(&room, &restricted, &withheld);
    expect(
        &room,
        &[
            "BUSINESS TYPE",
            "B2B software",
            "17.46",
            "112000 USD",
            "100000 EUR",
            "#1A365D",
        ],
        &[],
    );
    let sections = Some("product,brand,legal,integrations");
    for profile in [
        "monthly-update",
        "founder-briefing",
        "board-pack",
        "data-room",
    ] {
        let other = render(&root, "acme", profile, sections, None);
        expect(&other, &["App Store Connect"], &withheld);
        expect(&other, &[], &restricted);
    }
}

#[test]
fn private_settings_and_credentials_are_absent_before_compilation() {
    let temp = tempfile::tempdir().unwrap();
    let company = temp.path().join("acme");
    copy_dir_recursive(&companies().join("acme"), &company).unwrap();
    let flag = company.join("product/feature-flags.yaml");
    let settings = fs::read_to_string(&flag)
        .unwrap()
        .replace("current_value: true", "current_value: hiddenValue")
        .replace("TEMPLATE_IMPORT_ENABLED", "hiddenEnv");
    fs::write(&flag, settings).unwrap();
    let mut company_data = crate::loader::load_company_data(&company).unwrap();
    assert!(
        company_data
            .integrations
            .iter()
            .any(|i| i.typed_config.is_some() && !i.secret_bindings.is_empty())
    );
    super::separate_operating_links(&mut company_data);
    for connector in &company_data.integrations {
        assert!(
            connector.typed_config.is_none()
                && connector.config.is_none()
                && connector.secret_bindings.is_empty()
        );
    }
    let registers = crate::loader::operating_records(&company, None).unwrap();
    let serialized = serde_json::to_string(&registers).unwrap();
    expect(
        &serialized,
        &["appstoreconnect", "text withheld"],
        &[
            "A1B2C3D4E5",
            "APP_STORE_CONNECT_API_KEY",
            "ops/ios/app-store-connect-api-key",
            "hiddenEnv",
            "hiddenValue",
            "vendor-dpa-tracker.yaml",
            "app.acme-corp.example.com/runs/",
            "JetBrainsMono-Regular.ttf",
            "iban_last4",
        ],
    );
    assert_eq!(registers["integration"][0]["bindings"], 2);
    let position = company.join("financials/cash-positions/2026-03-31.yaml");
    let edited = fs::read_to_string(&position)
        .unwrap()
        .replace("17.46", "18.46");
    fs::write(position, edited).unwrap();
    let error = crate::loader::operating_records(&company, None).unwrap_err();
    assert!(error.to_string().contains("cash-position content hash"));
}

#[test]
fn dated_snapshots_never_backfill_an_earlier_campaign_or_count_private_videos() {
    if !available() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let creator = "creator-acme";
    let dest = root.path().join(creator);
    copy_dir_recursive(&companies().join(creator), &dest).unwrap();
    let appendix = |period| {
        render(
            root.path(),
            creator,
            "data-room",
            Some("operating-records"),
            Some(period),
        )
    };
    let q3 = appendix("2026-Q3");
    expect(
        &q3,
        &["Q3 2026 PipelineCo pre-roll campaign", "18500 USD"],
        &["34128", "42107", "29814", "partnerships@pipelineco"],
    );
    let october = appendix("2026-10");
    expect(
        &october,
        &[
            "34128",
            "42107",
            "29814",
            "2026-10-01",
            "View count",
            "When the sales dashboard is six hours late",
        ],
        &[
            "24780",
            "LagTrace07a",
            "Q3 2026 PipelineCo pre-roll campaign",
        ],
    );
    let path = dest.join("creator/videos/warehouse-lag.yaml");
    let video = fs::read_to_string(&path)
        .unwrap()
        .replace("privacy_status: public", "privacy_status: private");
    fs::write(path, video).unwrap();
    expect(
        &appendix("2026-10"),
        &["42107", "29814"],
        &["34128", "When the sales dashboard is six hours late"],
    );
    for profile in ["monthly-update", "founder-briefing", "board-pack"] {
        let other = render(root.path(), creator, profile, None, None);
        expect(
            &other,
            &[],
            &[
                "34128",
                "42107",
                "29814",
                "LagTrace07a",
                "partnerships@pipelineco",
            ],
        );
    }
}

#[test]
fn collection_paths_and_dates_are_preserved_per_record() {
    if !available() {
        return;
    }
    let root = companies();
    let records = |company, period| {
        render(
            &root,
            company,
            "data-room",
            Some("operating-records"),
            Some(period),
        )
    };
    expect(
        &records("forge", "2026-05"),
        &[
            "Review buffer stock",
            "Review the first production lot",
            "product/m42-sleeve",
            "product/wr80-ring",
        ],
        &["Release revision A"],
    );
    expect(
        &records("fieldwork", "2026-03"),
        &["Fieldwork Trust board of trustees", "2027-06-30"],
        &[],
    );
    expect(
        &records("acme", "2026-03"),
        &[
            "7300000 USD",
            "1100000 USD",
            "17.46",
            "Privacy classification",
        ],
        &[
            "112000 USD",
            "Berlin operations",
            "Browser theme support",
            "Mandatory onboarding tasks",
        ],
    );
    expect(
        &records("acme", "2026-01"),
        &["Mandatory onboarding tasks", "3 of 4", "Completed late 1"],
        &["4 of 4", "platform-rollback", "evidence/headcount/"],
    );
    expect(
        &records("acme", "2026-02"),
        &["Browser theme support"],
        &["Privacy classification", "7300000 USD", "Berlin operations"],
    );
}

#[test]
fn connector_addresses_never_reach_template_input_or_pdf() {
    let temp = tempfile::tempdir().unwrap();
    let company = temp.path().join("acme");
    copy_dir_recursive(&companies().join("acme"), &company).unwrap();
    let path = company.join("integrations/sources/app-store-connect.yaml");
    let source = fs::read_to_string(&path).unwrap().replace(
        "input_port:\n",
        "input_port:\n  endpoint: https://internal.example.test/daily?source=PrivateEndpoint\n",
    );
    fs::write(path, source).unwrap();
    let mut data = crate::loader::load_company_data(&company).unwrap();
    assert!(data.integrations.iter().any(|i| {
        i.input_port
            .as_ref()
            .and_then(|port| port.endpoint.as_deref())
            .is_some_and(|endpoint| endpoint.contains("PrivateEndpoint"))
    }));
    super::separate_operating_links(&mut data);
    let withheld = ["internal.example.test", "PrivateEndpoint"];
    expect(
        &serde_json::to_string(&data).unwrap(),
        &["app-store-connect-api"],
        &withheld,
    );
    let registers = crate::loader::operating_records(&company, None).unwrap();
    expect(&serde_json::to_string(&registers).unwrap(), &[], &withheld);
    assert_eq!(registers["integration"][0]["endpoint"], true);
    if available() {
        for profile in [
            "monthly-update",
            "board-pack",
            "founder-briefing",
            "data-room",
        ] {
            let text = render(temp.path(), "acme", profile, Some("integrations"), None);
            expect(
                &text,
                &["App Store Connect", "app-store-connect-api"],
                &withheld,
            );
            assert!(!text.contains("Endpoint declared"));
        }
        let private = render(
            temp.path(),
            "acme",
            "data-room",
            Some("operating-records"),
            None,
        );
        expect(
            &private,
            &["Endpoint declared Yes", "appstoreconnect"],
            &withheld,
        );
    }
}

#[test]
fn age_verification_only_declares_the_selected_detail() {
    let temp = tempfile::tempdir().unwrap();
    let company = temp.path().join("acme");
    copy_dir_recursive(&companies().join("acme"), &company).unwrap();
    let path = company.join("legal/privacy-classification.yaml");
    let source = fs::read_to_string(&path).unwrap();
    // Discriminator alternatives can carry additional, inactive keys.
    // Even the selected labels are free text and can carry private details.
    for (kind, details, selected) in [
        (
            "self-declared-dob",
            "provider: {nested: PrivateVendor}, flow: PrivateFlow",
            None,
        ),
        (
            "third-party-estimation",
            "provider: PrivateVendor, flow: PrivateFlow",
            Some("provider"),
        ),
        (
            "parental-consent",
            "provider: PrivateVendor, flow: PrivateFlow",
            Some("flow"),
        ),
    ] {
        fs::write(&path, format!("{source}\nage_gate:\n  minimum_age: 18\n  verification: {{kind: {kind}, {details}}}\n")).unwrap();
        let registers = crate::loader::operating_records(&company, None).unwrap();
        let method = &registers["privacy-classification"][0]["age_gate"]["verification"];
        assert_eq!(method["kind"], kind);
        let withheld = ["PrivateVendor", "PrivateFlow"];
        expect(&serde_json::to_string(&registers).unwrap(), &[], &withheld);
        let mut data = crate::loader::load_company_data(&company).unwrap();
        super::separate_operating_links(&mut data);
        expect(&serde_json::to_string(&data).unwrap(), &[], &withheld);
        for key in ["provider", "flow"] {
            assert_eq!(
                method.get(key),
                (selected == Some(key)).then_some(&serde_json::Value::Bool(true))
            );
        }
        if available() {
            let private = render(
                temp.path(),
                "acme",
                "data-room",
                Some("operating-records"),
                None,
            );
            expect(&private, &[kind], &withheld);
            assert_eq!(
                private.contains("Provider declared Yes"),
                selected == Some("provider")
            );
            assert_eq!(
                private.contains("Flow declared Yes"),
                selected == Some("flow")
            );
        }
    }
}
