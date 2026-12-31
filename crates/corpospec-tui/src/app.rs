pub use crate::browser::DataBrowserState;
use std::path::PathBuf;
use std::time::Instant;

use corpospec_ontology::*;
use corpospec_types::aggregate::CompanyData;
use corpospec_validate::ValidationReport;

/// Active screen in the TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Dashboard,
    Simulation,
    Runway,
    Dilution,
    Compliance,
    Consistency,
    Validation,
    DataBrowser,
    Report,
}

impl Screen {
    pub fn index(&self) -> usize {
        match self {
            Screen::Dashboard => 0,
            Screen::Simulation => 1,
            Screen::Runway => 2,
            Screen::Dilution => 3,
            Screen::Compliance => 4,
            Screen::Consistency => 5,
            Screen::Validation => 6,
            Screen::DataBrowser => 7,
            Screen::Report => 8,
        }
    }

    pub fn from_index(i: usize) -> Option<Self> {
        match i {
            0 => Some(Screen::Dashboard),
            1 => Some(Screen::Simulation),
            2 => Some(Screen::Runway),
            3 => Some(Screen::Dilution),
            4 => Some(Screen::Compliance),
            5 => Some(Screen::Consistency),
            6 => Some(Screen::Validation),
            7 => Some(Screen::DataBrowser),
            8 => Some(Screen::Report),
            _ => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Screen::Dashboard => "Dashboard",
            Screen::Simulation => "Simulation",
            Screen::Runway => "Runway",
            Screen::Dilution => "Dilution",
            Screen::Compliance => "Compliance",
            Screen::Consistency => "Consistency",
            Screen::Validation => "Validation",
            Screen::DataBrowser => "Data",
            Screen::Report => "Report",
        }
    }

    pub const ALL: [Screen; 9] = [
        Screen::Dashboard,
        Screen::Simulation,
        Screen::Runway,
        Screen::Dilution,
        Screen::Compliance,
        Screen::Consistency,
        Screen::Validation,
        Screen::DataBrowser,
        Screen::Report,
    ];
}

/// Input mode for the application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Editing,
}

/// Dashboard screen state.
#[derive(Debug, Default)]
pub struct DashboardState {
    pub scroll: u16,
    pub active_panel: usize,
}

/// Simulation screen state.
#[derive(Debug)]
pub struct SimulationState {
    pub headcount_source: Option<&'static str>,
    pub events: Vec<SimulationEvent>,
    pub horizon: usize,
    pub selected_row: usize,
    pub selected_event: Option<usize>,
    pub table_only: bool,
    pub scroll: u16,
    pub result: Option<SimulationOutput>,
    pub show_event_form: bool,
    pub event_form: EventFormState,
}

impl Default for SimulationState {
    fn default() -> Self {
        Self {
            headcount_source: None,
            events: Vec::new(),
            horizon: 24,
            selected_row: 0,
            selected_event: None,
            table_only: false,
            scroll: 0,
            result: None,
            show_event_form: false,
            event_form: EventFormState::default(),
        }
    }
}

/// Event form overlay state for simulation.
#[derive(Debug, Default)]
pub struct EventFormState {
    pub event_type: usize, // 0=CapitalInjection, 1=Hire, 2=RevenueStart, 3=OneTimeExpense
    pub fields: [String; 4], // month, amount/salary, role/growth_rate, description
    pub active_field: usize,
}

impl EventFormState {
    pub fn event_type_label(&self) -> &'static str {
        match self.event_type {
            0 => "Capital Injection",
            1 => "Hire",
            2 => "Revenue Start",
            3 => "One-Time Expense",
            _ => "Unknown",
        }
    }

    pub fn field_labels(&self) -> Vec<&'static str> {
        match self.event_type {
            0 => vec!["Month", "Amount"],
            1 => vec!["Month", "Monthly Salary", "Role"],
            2 => vec!["Month", "Monthly Amount", "Growth Rate"],
            3 => vec!["Month", "Amount", "Description"],
            _ => vec![],
        }
    }

    pub fn field_count(&self) -> usize {
        self.field_labels().len()
    }

    pub fn reset(&mut self) {
        self.event_type = 0;
        self.fields = Default::default();
        self.active_field = 0;
    }

    pub fn build_event(&self) -> Option<SimulationEvent> {
        let month: usize = self.fields[0].parse().ok()?;
        let amount = self.fields[1].parse::<f64>().ok()?;
        if !amount.is_finite() || amount <= 0.0 {
            return None;
        }
        match self.event_type {
            0 => Some(SimulationEvent::CapitalInjection { month, amount }),
            1 => {
                let role = if self.fields[2].is_empty() {
                    "employee".to_string()
                } else {
                    self.fields[2].clone()
                };
                Some(SimulationEvent::Hire {
                    month,
                    role,
                    monthly_salary: amount,
                })
            }
            2 => {
                let growth_rate = if self.fields[2].is_empty() {
                    0.0
                } else {
                    self.fields[2].parse::<f64>().ok()?
                };
                if !growth_rate.is_finite() || growth_rate < -1.0 {
                    return None;
                }
                Some(SimulationEvent::RevenueStart {
                    month,
                    monthly: amount,
                    growth_rate,
                })
            }
            3 => {
                let description = if self.fields[2].is_empty() {
                    None
                } else {
                    Some(self.fields[2].clone())
                };
                Some(SimulationEvent::OneTimeExpense {
                    month,
                    amount,
                    description,
                })
            }
            _ => None,
        }
    }
}

/// Runway screen state.
#[derive(Debug, Default)]
pub struct RunwayScreenState {
    pub scroll: u16,
    pub result: Option<RunwayResult>,
}

/// Dilution screen state.
#[derive(Debug)]
pub struct DilutionState {
    pub issuers: Vec<String>,
    pub issuer_index: Option<usize>,
    pub overissued: Vec<(String, u64)>,
    pub saved: Option<[String; 3]>,
    pub investment: String,
    pub pre_money: String,
    pub option_pool: String,
    pub active_field: usize,
    pub cursor_pos: usize,
    pub scenario: Option<DilutionScenario>,
    pub result: Option<DilutionResult>,
}

impl Default for DilutionState {
    fn default() -> Self {
        Self {
            issuers: Vec::new(),
            issuer_index: None,
            overissued: Vec::new(),
            saved: None,
            investment: "1000000".to_string(),
            pre_money: "10000000".to_string(),
            option_pool: "0".to_string(),
            active_field: 0,
            cursor_pos: 0,
            scenario: None,
            result: None,
        }
    }
}

impl DilutionState {
    /// Get mutable reference to the active field's string.
    pub fn active_field_text(&self) -> &str {
        match self.active_field {
            0 => &self.investment,
            1 => &self.pre_money,
            2 => &self.option_pool,
            _ => "",
        }
    }

    /// Get mutable reference to the active field's string.
    pub fn active_field_text_mut(&mut self) -> &mut String {
        match self.active_field {
            0 => &mut self.investment,
            1 => &mut self.pre_money,
            _ => &mut self.option_pool,
        }
    }

    /// Move cursor to end of active field (used when switching fields or entering edit mode).
    pub fn cursor_to_end(&mut self) {
        self.cursor_pos = self.active_field_text().len();
    }
}

/// Compliance screen state.
#[derive(Debug)]
pub struct ComplianceScreenState {
    pub framework: ComplianceFramework,
    pub scroll: u16,
    pub selected_control: usize,
    pub show_detail: bool,
    pub result: Option<ComplianceCheckResult>,
}

impl Default for ComplianceScreenState {
    fn default() -> Self {
        Self {
            framework: ComplianceFramework::Soc2,
            scroll: 0,
            selected_control: 0,
            show_detail: false,
            result: None,
        }
    }
}

/// Consistency screen state.
#[derive(Debug, Default)]
pub struct ConsistencyScreenState {
    pub(crate) observations: Vec<(String, String)>,
    pub(crate) okrs: Vec<corpospec_types::governance::Okr>,
    pub(crate) skip_equity: bool,
    pub(crate) skipped: Vec<&'static str>,
    pub(crate) error: Option<String>,
    pub scroll: u16,
    pub selected_violation: usize,
    pub result: Option<ConsistencyReport>,
}

/// Validation screen state.
#[derive(Debug, Default)]
pub struct ValidationScreenState {
    pub scroll: u16,
    pub selected_layer: usize,
    pub result: Option<ValidationReport>,
}

/// Report screen state.
#[derive(Debug, Default)]
pub struct ReportScreenState {
    pub scroll: u16,
    pub coverage: Option<String>,
    pub last_generated: Option<String>,
    pub last_generated_path: Option<std::path::PathBuf>,
}

/// Main application state.
pub struct App {
    pub screen: Screen,
    pub should_quit: bool,
    pub input_mode: InputMode,
    pub corpospec_root: PathBuf,
    /// CorpoSpec directory name within `corpospec_root` (e.g. `.corpospec`,
    /// or `acme` under a `examples` root).
    pub corpospec_dir_name: String,
    pub show_help: bool,

    // Data cache
    pub data: Option<CompanyData>,
    pub baseline: Option<FinancialBaseline>,
    pub load_error: Option<String>,
    pub financial_note: String,
    pub currency: String,
    pub equity_note: String,

    // Per-screen state
    pub dashboard: DashboardState,
    pub simulation: SimulationState,
    pub runway_state: RunwayScreenState,
    pub dilution: DilutionState,
    pub compliance: ComplianceScreenState,
    pub consistency: ConsistencyScreenState,
    pub validation: ValidationScreenState,
    pub data_browser: DataBrowserState,
    pub report: ReportScreenState,
    pub(crate) measures: crate::measures::Review,

    // Status bar
    pub status: Option<(String, Instant)>,
}

impl App {
    pub fn new(corpospec_root: PathBuf, corpospec_dir_name: String) -> Self {
        Self {
            screen: Screen::Dashboard,
            should_quit: false,
            input_mode: InputMode::Normal,
            // Glob discovery drops a leading "./". Anchor relative roots so
            // the browser, validation and report paths agree even after reload.
            corpospec_root: std::path::absolute(&corpospec_root).unwrap_or(corpospec_root),
            corpospec_dir_name,
            show_help: false,
            data: None,
            baseline: None,
            load_error: None,
            financial_note: String::new(),
            currency: String::new(),
            equity_note: String::new(),
            dashboard: DashboardState::default(),
            simulation: SimulationState::default(),
            runway_state: RunwayScreenState::default(),
            dilution: DilutionState::default(),
            compliance: ComplianceScreenState::default(),
            consistency: ConsistencyScreenState::default(),
            validation: ValidationScreenState::default(),
            data_browser: DataBrowserState::default(),
            report: ReportScreenState::default(),
            measures: Default::default(),
            status: None,
        }
    }

    /// Open the review when load_all reads this company. A path is never
    /// inferred from a company, a record or the current directory.
    pub fn with_measure_plan(mut self, path: PathBuf) -> Self {
        self.measures.path = Some(path);
        self.measures.active = true;
        self
    }

    pub fn set_status(&mut self, msg: String) {
        self.status = Some((msg, Instant::now()));
    }

    /// Check if status message has expired (after 5 seconds).
    pub fn status_text(&self) -> Option<&str> {
        self.status.as_ref().and_then(|(msg, when)| {
            if when.elapsed().as_secs() < 5 {
                Some(msg.as_str())
            } else {
                None
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_round_trip() {
        for s in Screen::ALL {
            assert_eq!(Screen::from_index(s.index()), Some(s));
        }
    }

    #[test]
    fn app_initial_state() {
        let app = App::new("/tmp/test".into(), ".corpospec".to_string());
        assert_eq!(app.screen, Screen::Dashboard);
        assert!(!app.should_quit);
        assert_eq!(app.input_mode, InputMode::Normal);
    }

    #[test]
    fn event_form_build_capital_injection() {
        let mut form = EventFormState::default();
        form.fields[0] = "3".to_string();
        form.fields[1] = "1000000".to_string();
        let event = form.build_event().unwrap();
        match event {
            SimulationEvent::CapitalInjection { month, amount } => {
                assert_eq!(month, 3);
                assert!((amount - 1_000_000.0).abs() < 0.01);
            }
            _ => panic!("wrong event type"),
        }
    }

    #[test]
    fn event_form_build_hire() {
        let mut form = EventFormState {
            event_type: 1,
            ..Default::default()
        };
        form.fields[0] = "2".to_string();
        form.fields[1] = "12000".to_string();
        form.fields[2] = "engineer".to_string();
        let event = form.build_event().unwrap();
        match event {
            SimulationEvent::Hire {
                month,
                monthly_salary,
                role,
            } => {
                assert_eq!(month, 2);
                assert!((monthly_salary - 12_000.0).abs() < 0.01);
                assert_eq!(role, "engineer");
            }
            _ => panic!("wrong event type"),
        }
    }

    #[test]
    fn status_expires() {
        let mut app = App::new("/tmp/test".into(), ".corpospec".to_string());
        app.status = Some((
            "test".to_string(),
            Instant::now() - std::time::Duration::from_secs(10),
        ));
        assert!(app.status_text().is_none());
    }

    // --- Screen invariants ---------------------------------------------

    #[test]
    fn screen_from_index_out_of_range() {
        // Indices 9..=usize::MAX must yield None; only 0..=8 are valid.
        assert!(Screen::from_index(9).is_none());
        assert!(Screen::from_index(100).is_none());
        assert!(Screen::from_index(usize::MAX).is_none());
    }

    #[test]
    fn screen_all_indices_match_position() {
        // The ALL array order must match each variant's index().
        for (i, s) in Screen::ALL.iter().enumerate() {
            assert_eq!(
                s.index(),
                i,
                "Screen::ALL[{i}] = {s:?} but index = {}",
                s.index()
            );
        }
    }

    #[test]
    fn screen_label_distinct_for_each_variant() {
        // Labels are user-visible: changing one accidentally is a bug.
        // Lock the current strings down.
        assert_eq!(Screen::Dashboard.label(), "Dashboard");
        assert_eq!(Screen::Simulation.label(), "Simulation");
        assert_eq!(Screen::Runway.label(), "Runway");
        assert_eq!(Screen::Dilution.label(), "Dilution");
        assert_eq!(Screen::Compliance.label(), "Compliance");
        assert_eq!(Screen::Consistency.label(), "Consistency");
        assert_eq!(Screen::Validation.label(), "Validation");
        assert_eq!(Screen::DataBrowser.label(), "Data");
        assert_eq!(Screen::Report.label(), "Report");
    }

    #[test]
    fn screen_labels_are_unique() {
        // No two screens should collide in the tab bar.
        let labels: Vec<&str> = Screen::ALL.iter().map(|s| s.label()).collect();
        let mut sorted = labels.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), labels.len(), "duplicate label: {labels:?}");
    }

    // --- EventFormState label / field metadata ------------------------

    #[test]
    fn event_form_state_event_type_labels() {
        let mut form = EventFormState {
            event_type: 0,
            ..Default::default()
        };
        assert_eq!(form.event_type_label(), "Capital Injection");
        form.event_type = 1;
        assert_eq!(form.event_type_label(), "Hire");
        form.event_type = 2;
        assert_eq!(form.event_type_label(), "Revenue Start");
        form.event_type = 3;
        assert_eq!(form.event_type_label(), "One-Time Expense");
    }

    #[test]
    fn event_form_state_unknown_event_type_label() {
        // Out-of-range event_type indices must not panic — they yield "Unknown".
        let form = EventFormState {
            event_type: 99,
            ..Default::default()
        };
        assert_eq!(form.event_type_label(), "Unknown");
        assert!(form.field_labels().is_empty());
        assert_eq!(form.field_count(), 0);
    }

    #[test]
    fn event_form_state_field_count_matches_labels() {
        let mut form = EventFormState::default();
        for et in 0..=3 {
            form.event_type = et;
            assert_eq!(
                form.field_count(),
                form.field_labels().len(),
                "field_count mismatch for event_type {et}"
            );
        }
    }

    #[test]
    fn event_form_state_capital_injection_two_fields() {
        let form = EventFormState::default();
        // event_type 0 = CapitalInjection
        assert_eq!(form.field_labels(), vec!["Month", "Amount"]);
    }

    #[test]
    fn event_form_state_revenue_start_three_fields() {
        let form = EventFormState {
            event_type: 2,
            ..Default::default()
        };
        assert_eq!(
            form.field_labels(),
            vec!["Month", "Monthly Amount", "Growth Rate"]
        );
    }

    #[test]
    fn event_form_state_reset_clears_all_fields() {
        let mut form = EventFormState {
            event_type: 2,
            fields: [
                "5".to_string(),
                "1000".to_string(),
                "0.1".to_string(),
                "stale".to_string(),
            ],
            active_field: 2,
        };
        form.reset();
        assert_eq!(form.event_type, 0);
        assert_eq!(form.active_field, 0);
        assert!(form.fields.iter().all(|s| s.is_empty()));
    }

    // --- EventFormState::build_event coverage -------------------------

    #[test]
    fn event_form_build_revenue_start() {
        let mut form = EventFormState {
            event_type: 2,
            ..Default::default()
        };
        form.fields[0] = "6".to_string();
        form.fields[1] = "5000".to_string();
        form.fields[2] = "0.05".to_string();
        let event = form.build_event().unwrap();
        match event {
            SimulationEvent::RevenueStart {
                month,
                monthly,
                growth_rate,
            } => {
                assert_eq!(month, 6);
                assert!((monthly - 5_000.0).abs() < 1e-9);
                assert!((growth_rate - 0.05).abs() < 1e-9);
            }
            _ => panic!("wrong event type"),
        }
    }

    #[test]
    fn event_form_build_revenue_start_blank_growth_defaults_zero() {
        // unwrap_or(0.0) when growth_rate field is empty / unparseable.
        let mut form = EventFormState {
            event_type: 2,
            ..Default::default()
        };
        form.fields[0] = "1".to_string();
        form.fields[1] = "100".to_string();
        // fields[2] left empty
        let event = form.build_event().unwrap();
        match event {
            SimulationEvent::RevenueStart { growth_rate, .. } => {
                assert_eq!(growth_rate, 0.0);
            }
            _ => panic!("wrong event type"),
        }
    }

    #[test]
    fn event_form_build_one_time_expense_with_description() {
        let mut form = EventFormState {
            event_type: 3,
            ..Default::default()
        };
        form.fields[0] = "9".to_string();
        form.fields[1] = "2500".to_string();
        form.fields[2] = "Notar".to_string();
        let event = form.build_event().unwrap();
        match event {
            SimulationEvent::OneTimeExpense {
                month,
                amount,
                description,
            } => {
                assert_eq!(month, 9);
                assert!((amount - 2_500.0).abs() < 1e-9);
                assert_eq!(description, Some("Notar".to_string()));
            }
            _ => panic!("wrong event type"),
        }
    }

    #[test]
    fn event_form_build_one_time_expense_blank_description_is_none() {
        let mut form = EventFormState {
            event_type: 3,
            ..Default::default()
        };
        form.fields[0] = "1".to_string();
        form.fields[1] = "100".to_string();
        // fields[2] empty -> None
        let event = form.build_event().unwrap();
        match event {
            SimulationEvent::OneTimeExpense { description, .. } => {
                assert!(description.is_none());
            }
            _ => panic!("wrong event type"),
        }
    }

    #[test]
    fn event_form_build_hire_blank_role_defaults_to_employee() {
        let mut form = EventFormState {
            event_type: 1,
            ..Default::default()
        };
        form.fields[0] = "2".to_string();
        form.fields[1] = "12000".to_string();
        // fields[2] empty -> "employee"
        let event = form.build_event().unwrap();
        match event {
            SimulationEvent::Hire { role, .. } => {
                assert_eq!(role, "employee");
            }
            _ => panic!("wrong event type"),
        }
    }

    #[test]
    fn event_form_build_invalid_month_returns_none() {
        let mut form = EventFormState::default();
        form.fields[0] = "not-a-number".to_string();
        form.fields[1] = "1000".to_string();
        assert!(form.build_event().is_none());
    }

    #[test]
    fn event_form_build_invalid_amount_returns_none() {
        let mut form = EventFormState::default();
        form.fields[0] = "1".to_string();
        form.fields[1] = "not-a-number".to_string();
        assert!(form.build_event().is_none());
    }

    #[test]
    fn event_form_build_unknown_event_type_returns_none() {
        let mut form = EventFormState {
            event_type: 99,
            ..Default::default()
        };
        form.fields[0] = "1".to_string();
        form.fields[1] = "1000".to_string();
        assert!(form.build_event().is_none());
    }

    // --- DilutionState ------------------------------------------------

    #[test]
    fn dilution_state_default_values() {
        let d = DilutionState::default();
        assert_eq!(d.investment, "1000000");
        assert_eq!(d.pre_money, "10000000");
        assert_eq!(d.option_pool, "0");
        assert_eq!(d.active_field, 0);
    }

    #[test]
    fn dilution_state_active_field_text_dispatch() {
        let d = DilutionState {
            investment: "A".to_string(),
            pre_money: "B".to_string(),
            option_pool: "C".to_string(),
            ..Default::default()
        };
        let mut d = d;
        d.active_field = 0;
        assert_eq!(d.active_field_text(), "A");
        d.active_field = 1;
        assert_eq!(d.active_field_text(), "B");
        d.active_field = 2;
        assert_eq!(d.active_field_text(), "C");
    }

    #[test]
    fn dilution_state_active_field_text_out_of_range_is_empty() {
        let d = DilutionState {
            active_field: 99,
            ..Default::default()
        };
        assert_eq!(d.active_field_text(), "");
    }

    #[test]
    fn dilution_state_cursor_to_end_matches_text_len() {
        let mut d = DilutionState {
            active_field: 0,
            ..Default::default()
        };
        d.cursor_to_end();
        assert_eq!(d.cursor_pos, "1000000".len());

        d.active_field = 2;
        d.cursor_to_end();
        assert_eq!(d.cursor_pos, "0".len());
    }

    #[test]
    fn dilution_state_active_field_text_mut_writes_back() {
        let mut d = DilutionState {
            active_field: 1,
            ..Default::default()
        };
        d.active_field_text_mut().push('X');
        assert!(d.pre_money.ends_with('X'));
    }

    // --- App + status -------------------------------------------------

    #[test]
    fn app_set_status_renders_in_text() {
        let mut app = App::new("/tmp/test".into(), ".corpospec".to_string());
        app.set_status("hello".to_string());
        assert_eq!(app.status_text(), Some("hello"));
    }
}
