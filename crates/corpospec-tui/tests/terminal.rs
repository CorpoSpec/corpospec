use corpospec_tui::{
    app::{App, Screen},
    data::load_all,
    event::handle_key,
    ui,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};
use std::path::PathBuf;

fn load(name: &str) -> App {
    let path = std::env::var_os("CORPOSPEC_EXAMPLES_ROOT")
        .map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
            PathBuf::from,
        )
        .join(name);
    let mut app = App::new(path, ".corpospec".into());
    load_all(&mut app);
    app
}
fn press(app: &mut App, code: KeyCode) {
    handle_key(app, KeyEvent::new(code, KeyModifiers::NONE));
}
fn type_in(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c))
    }
}
fn view(app: &App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
    terminal.draw(|f| ui::draw(f, app)).expect("draw");
    let buffer = terminal.backend().buffer();
    let mut text = String::new();
    for y in 0..height {
        for x in 0..width {
            text.push_str(buffer[(x, y)].symbol());
        }
        text.push('\n');
    }
    text
}

#[test]
fn trace_a_sale_in_both_directions_and_restore_the_exact_field_search() {
    let mut a = load("forge");
    type_in(&mut a, "//YAML/market/orders/cedar-bend.yaml/lines/0/offer");
    let search = view(&a, 126, 28);
    press(&mut a, KeyCode::Tab);
    let order = view(&a, 126, 28);
    for label in [
        "Links",
        "trade-order",
        "lines[0].offer",
        "operations/executions/sleeves.yaml",
        "Outgoing",
        "Incoming",
    ] {
        assert!(order.contains(label), "{label}\n{order}");
    }
    // The exact field, not the alphabetically first target, is selected.
    press(&mut a, KeyCode::Enter);
    let offer = view(&a, 126, 28);
    assert!(offer.contains("market/offers/m42.yaml"), "{offer}");
    type_in(&mut a, "f");
    let fields = view(&a, 100, 26);
    assert!(
        fields.contains("unit_price") && fields.contains("6800"),
        "{fields}"
    );
    press(&mut a, KeyCode::Esc);
    assert_eq!(offer, view(&a, 126, 28));
    press(&mut a, KeyCode::Esc);
    assert_eq!(order, view(&a, 126, 28));
    type_in(&mut a, "i");
    press(&mut a, KeyCode::Enter);
    let incoming = view(&a, 126, 28);
    assert!(
        incoming.contains("operations/executions/") && incoming.contains("execution"),
        "{incoming}"
    );
    for size in [(1, 1), (32, 9), (50, 15), (90, 18)] {
        let screen = view(&a, size.0, size.1);
        assert!(screen.contains("Links") || size.0 < 32, "{screen}");
    }
    press(&mut a, KeyCode::Tab);
    assert_eq!(search, view(&a, 126, 28));
    press(&mut a, KeyCode::Enter);
    type_in(&mut a, "l");
    assert_eq!(order, view(&a, 126, 28));
    type_in(&mut a, "r");
    assert!(!view(&a, 126, 28).contains("trade-order"));
}

#[test]
fn links_include_decision_front_matter_and_repeated_source_fields() {
    let mut a = load("forge");
    type_in(&mut a, "/0002-independent-release.md");
    press(&mut a, KeyCode::Tab);
    let screen = view(&a, 130, 28);
    assert!(
        screen.contains("bdr")
            && screen.contains("related[0]")
            && !screen.contains("decision_makers"),
        "{screen}"
    );
    type_in(&mut a, "f");
    assert!(view(&a, 130, 28).contains("decision_makers"));
    press(&mut a, KeyCode::Tab);
    press(&mut a, KeyCode::Esc);
    type_in(
        &mut a,
        "//YAML/knowledge/meetings/2026-03-26-release.yaml/chair",
    );
    press(&mut a, KeyCode::Tab);
    let screen = view(&a, 130, 28);
    assert!(
        screen.contains("attendees[0].person") && screen.contains("chair"),
        "{screen}"
    );
}

#[test]
fn boundaries_are_not_destinations_and_terminal_controls_never_reach_the_screen() {
    use std::{fs, time::SystemTime};
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("tui-boundaries-{}-{nonce}", std::process::id()));
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/forge");
    fs::create_dir(&root).unwrap();
    fs::create_dir_all(root.join("legal/policy-docs")).unwrap();
    fs::copy(fixture.join("manifest.yaml"), root.join("manifest.yaml")).unwrap();
    let policy = "legal/policy-docs/supplier-code.yaml";
    let document = fs::read_to_string(fixture.join(policy))
        .unwrap()
        .replace(
            "Metal origin, scrap recovery and reporting concerns",
            r#""Display\u202etest\u001b[0m\u2066""#,
        )
        .replace(
            "people/team/maren-rowick",
            "legal/policy-docs/supplier-code",
        );
    fs::write(root.join(policy), document).unwrap();
    fs::write(
        root.join("extra.yaml"),
        "id: people/team/cal-mossby\nnote: private-local\n",
    )
    .unwrap();
    let mut a = App::new(root.clone(), ".corpospec".into());
    load_all(&mut a);
    type_in(&mut a, "//YAML/legal/policy-docs/supplier-code.yaml/owner");
    press(&mut a, KeyCode::Tab);
    let screen = view(&a, 125, 22);
    for label in [
        "Untyped",
        "extra.yaml",
        "Artifact",
        "Wrong type",
        "Missing target",
        "Broken 2",
    ] {
        assert!(screen.contains(label), "{label}\n{screen}");
    }
    for private in [
        "private-local",
        "heat-origin.md",
        "cal-mossby",
        "entity/company",
    ] {
        assert!(!screen.contains(private), "{screen}");
    }
    for key in [KeyCode::Home, KeyCode::Down, KeyCode::Down, KeyCode::Down] {
        press(&mut a, key);
        let before = view(&a, 92, 22);
        press(&mut a, KeyCode::Enter);
        assert_eq!(before, view(&a, 92, 22));
    }
    type_in(&mut a, "f");
    let fields = view(&a, 125, 32);
    assert!(
        fields.contains("Display") && fields.contains("test"),
        "{fields}"
    );
    assert!(!fields.contains(['\u{202e}', '\u{2066}', '\u{1b}']));
    press(&mut a, KeyCode::Tab);
    press(&mut a, KeyCode::Esc);
    type_in(&mut a, "/extra.yaml");
    press(&mut a, KeyCode::Tab);
    assert!(view(&a, 90, 15).contains("Links unavailable"));
    // A failed graph rebuild must leave source fields usable and drop old links.
    fs::write(root.join(policy), "id: legal/policy-docs/supplier-code\n").unwrap();
    type_in(&mut a, "r/supplier-code.yaml");
    assert!(view(&a, 92, 22).contains("supplier-code.yaml"));
    press(&mut a, KeyCode::Tab);
    let invalid = view(&a, 92, 22);
    assert!(
        invalid.contains("invalid") && !invalid.contains("Untyped"),
        "{invalid}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn current_directory_with_relative_company_path_opens_the_yaml_browser() {
    let mut app = App::new(".".into(), "../../examples/relay".into());
    load_all(&mut app);
    assert!(app.load_error.is_none(), "{:?}", app.load_error);
    type_in(&mut app, "8y/mitigation");
    press(&mut app, KeyCode::Enter);
    let tree = view(&app, 120, 32);
    assert!(
        tree.contains("mitigation") && tree.contains("register.yaml"),
        "{tree}"
    );
}

#[test]
fn incomplete_share_records_disable_dilution_without_hiding_source_data() {
    use std::{fs, time::SystemTime};
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("tui-equity-{}-{nonce}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let acme = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/acme");
    for path in [
        "manifest.yaml",
        "entity/equity/stock-classes/common-a.yaml",
        "entity/equity/stakeholders/alex-chen.yaml",
    ] {
        let dest = root.join(path);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(acme.join(path), dest).unwrap();
    }
    let mut app = App::new(root.clone(), ".corpospec".into());
    load_all(&mut app);
    assert!(app.dilution.result.is_some(), "{:?}", app.load_error);
    let checks = app.consistency.result.as_ref().unwrap().checks_run;
    for collection in ["stock-classes", "stakeholders"] {
        let rel = format!("entity/equity/{collection}/incomplete");
        let path = root.join(format!("{rel}.yaml"));
        fs::write(&path, format!("id: {rel}\n")).unwrap();
        load_all(&mut app);
        assert!(app.load_error.is_none(), "{:?}", app.load_error);
        type_in(&mut app, "1");
        assert!(view(&app, 90, 21).contains("1 invalid"));
        assert!(app.dilution.result.is_none() && app.dilution.scenario.is_none());
        assert_eq!(
            app.consistency.result.as_ref().unwrap().checks_run + 1,
            checks
        );
        type_in(&mut app, "4");
        assert!(view(&app, 90, 21).contains("Invalid equity records"));
        type_in(&mut app, "/incomplete");
        assert!(view(&app, 120, 25).contains("incomplete.yaml"));
        press(&mut app, KeyCode::Esc);
        fs::remove_file(path).unwrap();
    }
    let tx = "entity/equity/transactions/2025-06-15-alex-chen.yaml";
    let target = root.join(tx);
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    let content = fs::read_to_string(acme.join(tx)).unwrap();
    fs::write(&target, &content).unwrap();
    load_all(&mut app);
    assert!(app.dilution.result.is_some());
    fs::write(target, content.replace("CA-001", "CA-002")).unwrap();
    load_all(&mut app);
    assert!(app.dilution.result.is_none());
    type_in(&mut app, "6");
    assert!(view(&app, 100, 24).contains("content_hash"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn dilution_respects_class_authority_and_direct_shareholders() {
    let mut acme = load("acme");
    type_in(&mut acme, "4");
    let screen = view(&acme, 120, 25);
    assert!(screen.contains("Authorize 1575000 shares"), "{screen}");
    let roastery = load("roastery");
    assert_eq!(roastery.dilution.scenario.unwrap().total_outstanding, 100);
}

#[test]
fn scoped_metric_coverage_includes_each_depot_without_duplicate_findings() {
    let mut app = load("relay");
    type_in(&mut app, "6");
    let screen = view(&app, 120, 25);
    let warnings = if corpospec_bridge::today().as_str() >= "2026-06-03" {
        0
    } else {
        8
    };
    assert!(
        screen.contains(&format!("Checks 1 · Errors 0 · Warnings {warnings}")),
        "{screen}"
    );
}

#[test]
fn acme_checks_each_class_statement_and_dated_metric() {
    let mut app = load("acme");
    type_in(&mut app, "6");
    let report = app.consistency.result.as_ref().unwrap();
    // Expiring contracts can add further errors after this fixture was written.
    assert_eq!((report.checks_run, report.warnings), (14, 23));
    assert!(report.errors >= 1);
    assert!(
        !report
            .violations
            .iter()
            .any(|v| v.description.contains("/arr'"))
    );
    app.consistency.selected_violation = report
        .violations
        .iter()
        .position(|v| v.check == "equity_authorized_shares")
        .expect("overissued common stock");
    let screen = view(&app, 120, 25);
    assert!(
        screen.contains("Critical") && screen.contains("common-a"),
        "{screen}"
    );
    assert!(
        screen.contains("10250000") && screen.contains("10000000"),
        "{screen}"
    );
    assert!(screen.contains("payroll reconciliation"), "{screen}");
}

#[test]
fn statement_headcount_and_cash_are_preserved_across_simulation_events() {
    let mut app = load("acme");
    let dash = view(&app, 120, 28);
    assert!(dash.contains("Staff 47"), "{dash}");
    type_in(&mut app, "2");
    let projection = view(&app, 120, 28);
    assert!(projection.contains("statement"), "{projection}");
    let first = &app.simulation.result.as_ref().unwrap().months[0];
    assert_eq!(
        (first.headcount, first.cash_position, first.burn_rate),
        (47, 6_945_000., 355_000.)
    );
    type_in(&mut app, "e");
    press(&mut app, KeyCode::Right);
    type_in(&mut app, "0");
    press(&mut app, KeyCode::Tab);
    type_in(&mut app, "1000");
    press(&mut app, KeyCode::Enter);
    let first = &app.simulation.result.as_ref().unwrap().months[0];
    assert_eq!((first.headcount, first.cash_position), (48, 6_944_000.));
}

#[test]
fn acme_round_discloses_existing_class_and_post_round_gaps() {
    let mut app = load("acme");
    type_in(&mut app, "4");
    let before = view(&app, 98, 21);
    assert!(
        before.contains("common-a") && before.contains("250000"),
        "{before}"
    );
    assert_eq!(
        app.dilution.result.as_ref().unwrap().new_option_pool_shares,
        0
    );
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Home);
    type_in(&mut app, "1");
    press(&mut app, KeyCode::Enter);
    let after = view(&app, 98, 21);
    assert!(
        after.contains("16194444") && after.contains("3194444"),
        "{after}"
    );
    assert!(after.contains("Outstanding shares only"), "{after}");
    assert!(view(&app, 44, 13).contains("common-a"));
}

#[test]
fn revenue_events_cannot_replace_each_other_or_fall_outside_the_horizon() {
    let mut app = load("acme");
    type_in(&mut app, "2");
    for _ in 0..2 {
        type_in(&mut app, "e");
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Right);
        type_in(&mut app, "19");
        press(&mut app, KeyCode::Tab);
        type_in(&mut app, "50000");
        press(&mut app, KeyCode::Enter);
    }
    assert_eq!(app.simulation.events.len(), 1);
    assert!(app.simulation.show_event_form);
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Left);
    assert_eq!(app.simulation.horizon, 24);
    assert!(view(&app, 100, 25).contains("outside"));
}

#[test]
fn every_public_company_has_a_dashboard_and_all_nine_screens() {
    for name in [
        "acme",
        "creator-acme",
        "forge",
        "fieldwork",
        "roastery",
        "studio",
        "swim",
        "relay",
    ] {
        let mut a = load(name);
        assert!(a.load_error.is_none(), "{name}: {:?}", a.load_error);
        let dash = view(&a, 100, 28);
        assert!(dash.contains("YAML"), "{name}\n{dash}");
        for screen in Screen::ALL {
            let key = char::from_digit(screen.index() as u32 + 1, 10).expect("digit");
            press(&mut a, KeyCode::Char(key));
            assert_eq!(a.screen, screen);
            for (w, h) in [(1, 1), (24, 6), (44, 12), (80, 24), (144, 42)] {
                let page = view(&a, w, h);
                if w >= 44 {
                    assert!(page.contains(screen.label()), "{name}\n{page}");
                }
            }
        }
        type_in(&mut a, "/manifest.yaml");
        press(&mut a, KeyCode::Tab);
        let record = view(&a, 82, 16);
        assert!(
            record.contains("Links")
                && record.contains("manifest.yaml")
                && !record.contains("unavailable"),
            "{name}\n{record}"
        );
        type_in(&mut a, "f");
        assert!(view(&a, 82, 16).contains("company_id"), "{name}");
    }
}

#[test]
fn search_reveals_nested_source_fields_outside_the_report_model() {
    let mut a = load("creator-acme");
    type_in(&mut a, "/thumbnail_impressions_ctr");
    assert_eq!(a.screen, Screen::DataBrowser);
    let hits = view(&a, 112, 22);
    assert!(
        hits.contains("4.42") && hits.contains("2026-04-29.yaml"),
        "{hits}"
    );
    press(&mut a, KeyCode::Enter);
    let tree = view(&a, 112, 22);
    assert!(tree.contains("thumbnail_impressions_ctr"), "{tree}");
    press(&mut a, KeyCode::Left);
    let parent = view(&a, 112, 22);
    assert!(parent.contains("2026-04-29.yaml"), "{parent}");
    type_in(&mut a, "/不存在");
    assert!(view(&a, 52, 15).contains("No matches"));
    press(&mut a, KeyCode::Esc);
    press(&mut a, KeyCode::End);
    let last = view(&a, 52, 15);
    type_in(&mut a, "jjjjj");
    assert_eq!(last, view(&a, 52, 15));
}

#[test]
fn missing_directory_clears_previous_derived_data_and_search_hits() {
    let mut a = load("acme");
    type_in(&mut a, "/cash");
    press(&mut a, KeyCode::Enter);
    a.corpospec_root.push("nonexistent");
    type_in(&mut a, "r");
    assert!(a.data.is_none() && a.load_error.is_some());
    assert!(a.dilution.scenario.is_none() && a.dilution.result.is_none());
    assert!(a.consistency.result.is_none() && a.compliance.result.is_none());
    assert!(a.validation.result.is_none());
    assert!(view(&a, 80, 24).contains("manifest.yaml"));
}

#[test]
fn shortcuts_open_specific_folders_the_aggregate_and_the_schema_inventory() {
    let mut a = load("fieldwork");
    press(&mut a, KeyCode::Enter);
    assert!(view(&a, 100, 24).contains("/YAML/entity"));
    type_in(&mut a, "a");
    assert!(view(&a, 100, 24).contains("/Report"));
    type_in(&mut a, "i");
    let screen = view(&a, 100, 24);
    assert!(screen.contains("/Inventory/roots"), "{screen}");
    type_in(&mut a, "y");
    assert!(view(&a, 100, 24).contains("/YAML"));
    type_in(&mut a, "]");
    assert_eq!(a.screen, Screen::Report);
    type_in(&mut a, "]");
    assert_eq!(a.screen, Screen::Dashboard);
    let financial = view(&a, 90, 25);
    assert!(
        financial.contains("40k") && financial.contains("21k") && financial.contains("3 mo"),
        "{financial}"
    );
    let mut a = load("relay");
    type_in(&mut a, "2");
    assert!(view(&a, 80, 22).contains("Add a complete financial"));
    type_in(&mut a, "?");
    assert!(view(&a, 80, 22).contains("9 Report"));
    press(&mut a, KeyCode::Esc);
    assert!(!a.show_help);
}

#[test]
fn selecting_months_does_not_delete_events_and_selected_rows_follow_the_cursor() {
    let mut a = load("acme");
    type_in(&mut a, "2e0");
    press(&mut a, KeyCode::Tab);
    type_in(&mut a, "100");
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.simulation.events.len(), 1);
    press(&mut a, KeyCode::Tab);
    for _ in 0..4 {
        press(&mut a, KeyCode::PageDown)
    }
    type_in(&mut a, "d");
    assert_eq!(a.simulation.events.len(), 1);
    let compact = view(&a, 53, 15);
    assert!(
        compact.contains("23  ") && compact.contains("USD"),
        "{compact}"
    );
    type_in(&mut a, "v");
    let wide = view(&a, 86, 20);
    assert!(wide.contains("Revenue") && wide.contains("Costs"));
    press(&mut a, KeyCode::Tab);
    type_in(&mut a, "d");
    assert!(a.simulation.events.is_empty());
    assert_eq!(a.simulation.selected_event, None);
    type_in(&mut a, "h");
    assert_eq!(a.simulation.selected_row, 17);
    type_in(&mut a, "e19");
    press(&mut a, KeyCode::Tab);
    type_in(&mut a, "120");
    press(&mut a, KeyCode::Enter);
    assert!(a.simulation.show_event_form && a.simulation.events.is_empty());
}

#[test]
fn dilution_edit_is_numeric_and_escape_restores_the_original_terms() {
    let mut a = load("acme");
    type_in(&mut a, "4");
    let before = a.dilution.investment.clone();
    press(&mut a, KeyCode::Enter);
    type_in(&mut a, "é漢字");
    assert_eq!(a.dilution.investment, before);
    press(&mut a, KeyCode::Home);
    type_in(&mut a, "25");
    assert!(view(&a, 80, 23).contains("251000000"));
    press(&mut a, KeyCode::Esc);
    assert_eq!(a.dilution.investment, before);
    assert!(a.dilution.result.is_some());
}

#[test]
fn validation_uses_the_same_direct_company_root_and_displays_layer_seven() {
    let mut a = load("forge");
    type_in(&mut a, "7");
    press(&mut a, KeyCode::Enter);
    let r = a
        .validation
        .result
        .as_ref()
        .expect("ran validation on direct root");
    assert_eq!(r.layers.len(), 7);
    assert!(r.passed, "{r:?}");
    type_in(&mut a, "jjjjjj");
    let screen = view(&a, 92, 25);
    let l = &a.validation.result.as_ref().expect("report").layers[6];
    assert!(screen.contains(&l.name), "{screen}");
    if !l.insights.is_empty() {
        assert!(screen.contains(&l.insights[0].path), "{screen}");
    }
}

#[test]
fn report_coverage_can_reach_the_last_schema_and_return_home() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut a = App::new(root, "examples/swim".into());
    load_all(&mut a);
    type_in(&mut a, "9c");
    let first = view(&a, 85, 21);
    let coverage = a.report.coverage.as_deref().expect("coverage");
    let last = coverage
        .lines()
        .take_while(|line| !line.is_empty())
        .last()
        .expect("last schema")
        .split_whitespace()
        .nth(1)
        .expect("slug")
        .to_string();
    for _ in 0..30 {
        press(&mut a, KeyCode::PageDown)
    }
    let end = view(&a, 85, 21);
    assert!(!first.contains(&last) && end.contains(&last), "{end}");
    press(&mut a, KeyCode::Home);
    assert!(!view(&a, 85, 21).contains(&last));
}

#[test]
fn unicode_multiline_scalar_wraps_without_slicing_bytes() {
    let mut a = load("studio");
    type_in(&mut a, "/description");
    press(&mut a, KeyCode::Enter);
    let path = ui::data_browser::path_at_cursor(&a).expect("field");
    assert!(
        path.starts_with("/YAML/") && path.ends_with("/description"),
        "{path}"
    );
    press(&mut a, KeyCode::Enter);
    press(&mut a, KeyCode::PageDown);
    let page = view(&a, 39, 13);
    assert!(
        page.contains("Esc return") || page.contains("scroll"),
        "{page}"
    );
    press(&mut a, KeyCode::Home);
    press(&mut a, KeyCode::Esc);
    assert_eq!(ui::data_browser::path_at_cursor(&a), Some(path));
}

#[test]
fn nested_positions_and_issuer_selection_never_mix_authorizations() {
    use std::{fs, time::SystemTime};
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("tui-issuer-{}-{nonce}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let acme = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/acme");
    fs::copy(acme.join("manifest.yaml"), root.join("manifest.yaml")).unwrap();
    let mut app = App::new(root.clone(), ".corpospec".into());
    for (issuer, units) in [("east", 10), ("west", 20)] {
        let class = format!("entity/equity/stock-classes/{issuer}");
        let holder = format!("entity/shareholders/{issuer}");
        for (dir, row) in [
            (
                "entity/equity/stock-classes",
                serde_json::json!({"id":class,"entity":format!("entity/{issuer}"),"type":"common","name":"Units","authorized_shares":10,"status":"active"}),
            ),
            (
                "entity/shareholders",
                serde_json::json!({"id":holder,"entity":format!("entity/{issuer}"),"party":"people/team/owner","kind":"founder","status":"active",
              "holdings":[{"share_class":class,"units":units,"voting_units":units,"vesting":false}],
              "fully_diluted_voting_pct":100,"fully_diluted_economic_pct":100,"board_representation":"none",
              "onboarded_at":"2025-01-01","confidentiality":"restricted"}),
            ),
        ] {
            let folder = root.join(dir).join("nested");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(format!("{issuer}.yaml")), row.to_string()).unwrap();
        }
    }
    fs::write(root.join("entity/shareholders/treasury.yaml"), serde_json::json!({
        "id":"entity/shareholders/treasury","entity":"entity/west","party":"entity/west","kind":"treasury",
        "status":"active","holdings":[{"share_class":"entity/equity/stock-classes/west","units":2,"voting_units":0,"vesting":false}],
        "fully_diluted_voting_pct":0,"fully_diluted_economic_pct":0,"board_representation":"none",
        "onboarded_at":"2025-01-01","confidentiality":"restricted"
    }).to_string()).unwrap();
    load_all(&mut app);
    type_in(&mut app, "4");
    let screen = view(&app, 100, 22);
    assert!(
        app.dilution.scenario.is_none() && screen.contains("issuer"),
        "{screen}"
    );
    type_in(&mut app, "i");
    let east = view(&app, 100, 22);
    assert!(
        east.contains("entity/east") && app.dilution.overissued.is_empty(),
        "{east}"
    );
    assert_eq!(
        app.dilution.scenario.as_ref().unwrap().total_outstanding,
        10
    );
    type_in(&mut app, "i");
    let west = view(&app, 100, 22);
    assert!(
        west.contains("entity/west")
            && west.contains("shortfall 12")
            && west.contains("2 treasury excluded"),
        "{west}"
    );
    assert_eq!(
        app.dilution.scenario.as_ref().unwrap().total_outstanding,
        20
    );
    type_in(&mut app, "i");
    assert!(app.dilution.overissued.is_empty());
    fs::remove_dir_all(root).unwrap();
}
