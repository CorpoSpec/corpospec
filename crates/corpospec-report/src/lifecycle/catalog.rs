use super::{Assessment, Evidence, Finding, Inventory, Snapshot, Status};

// A discovery index. Membership here never constitutes a mandatory checklist.
// Every published root has exactly one starting point, including optional and
// industry-specific records. Real business dependencies belong in a plan.
const AREAS: &[(&str, &str, &str)] = &[
    (
        "explore",
        "Discover demand and define a strategy",
        "market-sizing competitor icp gtm-strategy okr scenario ab-experiment",
    ),
    (
        "form",
        "Form the business and assign ownership",
        "manifest entity jurisdiction-de shareholder stakeholder ubo share-register cap-table stock-class equity-transaction ownership-link",
    ),
    (
        "finance",
        "Fund growth and manage capital",
        "round debt convertible-instrument-doc use-of-funds term-sheet option-plan investment-vehicle dividend-distribution investor-update",
    ),
    (
        "govern",
        "Make and review decisions",
        "board board-committee bdr resolution meeting-record policy risk-register whistleblower-report company-model delegation approval-decision",
    ),
    (
        "staff",
        "Recruit, equip and develop a team",
        "org-structure person role job-requisition employment-contract work-assignment onboarding-plan workforce-entry skill skill-profile training-module training-completion career-ladder compensation-history benefit-plan leave engagement-survey pay-equity-audit payslip performance-review performance-review-cycle works-council statutory-contribution year-end-form payroll-batch leave-policy",
    ),
    (
        "design",
        "Build and price an offering",
        "product product-family product-feature product-feature-flags product-identifier product-aso product-localization product-platform-config feature-matrix roadmap-initiative intellectual-property pricing-plan monetization services-pricing item-revision offer",
    ),
    (
        "acquire",
        "Reach an audience and win business",
        "brand-architecture brand-asset-catalog brand-colors brand-foundation brand-iconography brand-logo brand-photography brand-portfolio brand-typography brand-voice campaign channel audience-snapshot content-asset content-series video digital-product lead opportunity sponsorship brand-use publication-outlet publication",
    ),
    (
        "contract",
        "Onboard customers and partners",
        "customer contract partnership-agreement consent-record dpa service-level-agreement trade-order subscription agreement-obligation",
    ),
    (
        "deliver",
        "Operate, release and support services",
        "api-endpoint integration mcp-server mcp-tool feature-flag change-request release-record service-catalog-entry runbook process-map sop knowledge-artefact vendor vendor-risk-assessment knowledge-term location execution service-series stock-movement customer-return integration-binding integration-run",
    ),
    (
        "collect",
        "Bill, collect and pay",
        "invoice-issued invoice-received bank-account bank-transaction reconciliation revenue-stream accrual-schedule cash-account settlement",
    ),
    (
        "retain",
        "Measure retention and outcomes",
        "metric kpi-definition cohort customer-health metric-observation metric-snapshot",
    ),
    (
        "protect",
        "Protect access, privacy and trust",
        "access-review security-control control vulnerability penetration-test software-bill-of-materials asset-inventory subprocessor gdpr-dpia gdpr-processing-record privacy-classification gdpr-subject-request",
    ),
    (
        "recover",
        "Resolve incidents and restore delivery",
        "incident security-incident disaster-recovery-plan business-continuity-plan insurance-policy",
    ),
    (
        "close",
        "Close the books and review performance",
        "coa accounting-period journal trial-balance financial-model cash-position cash-forecast fixed-asset tax-profile tax-liability tax-return",
    ),
    (
        "assure",
        "Review obligations and impact",
        "audit-evidence compliance-obligation regulatory-filing policy-doc legal-action-item litigation emissions-inventory sustainability-disclosure supply-chain-due-diligence impact-observation",
    ),
    (
        "expand",
        "Operate across entities and currencies",
        "operating-segment intercompany consolidation fx-policy fx-exposure fx-rate-table",
    ),
    (
        "transition",
        "Transfer ownership, retire or wind down",
        "entity-lifecycle product-lifecycle termination retention-schedule retention-action",
    ),
];

impl Assessment {
    /// Presence of one or more valid records in each area. There is deliberately
    /// no pass percentage across stages or applicability inferred from industry.
    pub fn explore(snapshot: &Snapshot) -> Self {
        Self::catalog(snapshot.inventory())
    }

    pub(super) fn catalog(inventory: &Inventory) -> Self {
        let mut report = Self::new(inventory, "catalog", None);
        for &(id, title, slugs) in AREAS {
            let checks: Vec<_> = slugs
                .split_whitespace()
                .map(|slug| {
                    let usage = &inventory.roots[slug];
                    Evidence {
                        schema: slug.to_string(),
                        selected: usage.records,
                        matched: usage.records,
                        invalid: usage.invalid,
                        met: usage.records > 0,
                        tested_fields: Default::default(),
                        failed_fields: Default::default(),
                    }
                })
                .collect();
            let status = if checks.iter().any(|c| c.met) {
                Status::Observed
            } else {
                Status::Missing
            };
            report.stages.push(Finding {
                id: id.to_string(),
                title: title.to_string(),
                status,
                after: vec![],
                previous: None,
                blocked_by: vec![],
                checks,
            });
        }
        report
    }
}

#[test]
fn every_published_record_has_one_lifecycle_entry() {
    let mut actual: Vec<_> = AREAS
        .iter()
        .flat_map(|(_, _, s)| s.split_whitespace())
        .collect();
    let mut expected: Vec<_> = corpospec_types::published_roots().map(|r| r.slug).collect();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected);
}
