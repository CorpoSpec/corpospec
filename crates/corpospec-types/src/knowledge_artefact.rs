//! Knowledge artefact
//!
//! Long-form internal knowledge: wiki entries, FAQs, tutorials,
//! architecture documents, runbooks-adjacent reference material.
//! Sidesteps the typical "wiki rot" anti-pattern by enforcing:
//!  - Single named owner.
//!  - Mandatory review-cadence target.
//!  - Cross-references to authoritative pillars (BDRs, SOPs, runbooks,
//!    products) — knowledge is *secondary* to the source of truth.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Artefact kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeKind {
    /// Frequently-asked questions list.
    Faq,
    /// Step-by-step tutorial.
    Tutorial,
    /// Reference / explanation.
    Reference,
    /// Architecture / design doc.
    Architecture,
    /// Decision log (lightweight — heavyweight goes to BDR).
    DecisionLog,
    /// Glossary / vocabulary entry.
    Glossary,
    /// Onboarding doc.
    Onboarding,
    /// Concept / mental-model overview.
    Concept,
    /// Postmortem (lessons-learned write-up).
    Postmortem,
    /// Internal blog / journal entry.
    JournalEntry,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ArtefactStatus {
    Draft,
    Published,
    /// Stale — past review-cadence.
    Stale,
    /// Superseded by a newer artefact.
    Superseded,
    Archived,
}

/// Audience.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ArtefactAudience {
    /// Internal-only.
    Internal,
    /// External / customer-facing.
    Customer,
    /// Public (open-source / website).
    Public,
}

/// Knowledge-artefact record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct KnowledgeArtefact {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: KnowledgeKind,
    pub status: ArtefactStatus,
    pub audience: ArtefactAudience,
    pub title: String,
    /// Short summary / TL;DR.
    pub summary: String,
    /// PathRef to the body artefact (Markdown / Notion / wiki).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub body_ref: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// Co-maintainers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub contributors: Vec<PathRef>,
    pub created_at: IsoDate,
    pub last_reviewed: IsoDate,
    /// Review-cadence ISO 8601 duration.
    pub review_cadence: String,
    pub next_review_due: IsoDate,
    /// Cross-references to authoritative pillars.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr", "sop", "runbook", "product"])))]
    pub references: Vec<PathRef>,
    /// PathRefs to predecessor artefacts, in chronological order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["knowledge-artefact"])))]
    pub supersedes: Vec<PathRef>,
    /// Free-form search tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub confidentiality: Confidentiality,
}

impl KnowledgeArtefact {
    /// Whether the artefact is stale against a given `today`.
    pub fn is_stale(&self, today: &IsoDate) -> bool {
        today.0.as_str() > self.next_review_due.0.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_artefact() -> KnowledgeArtefact {
        KnowledgeArtefact {
            id: PathRef("knowledge/architecture/design-overview".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: KnowledgeKind::Architecture,
            status: ArtefactStatus::Published,
            audience: ArtefactAudience::Public,
            title: "Service architecture".into(),
            summary: "How to organize a repository and reference other records.".into(),
            body_ref: PathRef("knowledge/architecture/design-overview.md".into()),
            owner: PathRef("people/team/member".into()),
            contributors: vec![],
            created_at: IsoDate("2026-01-01".into()),
            last_reviewed: IsoDate("2026-05-10".into()),
            review_cadence: "P12M".into(),
            next_review_due: IsoDate("2027-05-10".into()),
            references: vec![
                PathRef("governance/decisions/0001-sample".into()),
                PathRef("governance/decisions/0002-example".into()),
            ],
            supersedes: vec![],
            tags: vec!["architecture".into(), "catalog".into(), "v1".into()],
            confidentiality: Confidentiality::Public,
        }
    }

    #[test]
    fn is_stale_false_before_due() {
        let a = sample_artefact();
        assert!(!a.is_stale(&IsoDate("2026-12-01".into())));
    }

    #[test]
    fn is_stale_true_after_due() {
        let a = sample_artefact();
        assert!(a.is_stale(&IsoDate("2027-12-01".into())));
    }
}
