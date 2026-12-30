//! Records for publishing, rights, organisational knowledge, data retention
//! and measured impact. See STEWARDSHIP.md for the date and evidence rules.

use crate::common::{IsoCountry, IsoDate, PathRef};
use crate::foundation::{MAX_SCALE, Quantity};
use crate::retention_schedule::DispositionAction;
use serde::{Deserialize, Serialize};

/// Permission for one entity to use one asset revision on a named medium.
/// An internal asset can be approved without a registered trademark or licence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrandUse {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Entity authorised to use this asset.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-portfolio", "brand-foundation"])))]
    pub brand: Option<PathRef>,
    /// When set, asset must be a unique slug in this catalogue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-asset-catalog"])))]
    pub catalog: Option<PathRef>,
    pub asset: String,
    pub revision: String,
    pub medium: String,
    pub purpose: String,
    /// Empty means no geographic restriction recorded for this use.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub territories: Vec<IsoCountry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract", "intellectual-property"])))]
    pub rights_record: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["campaign"])))]
    pub campaign: Option<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role", "entity"])))]
    pub approved_by: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence: PathRef,
    pub approved_on: IsoDate,
    pub valid_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn_on: Option<IsoDate>,
}

impl BrandUse {
    /// Inclusive validity interval. Withdrawal takes effect on the named day.
    pub fn effective_on(&self, day: &IsoDate) -> bool {
        self.approved_on.0 <= day.0
            && self.valid_from.0 <= day.0
            && self.valid_until.as_ref().is_none_or(|end| day.0 <= end.0)
            && self.withdrawn_on.as_ref().is_none_or(|end| day.0 < end.0)
    }
}

/// A distribution surface. A mailing list, radio station or physical
/// registry can be recorded without provider credentials or video counters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PublicationOutlet {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub name: String,
    /// Business-defined medium, matched literally to linked use permissions.
    pub medium: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    /// Optional link to a separately synchronised video channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["channel"])))]
    pub channel: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub territories: Vec<IsoCountry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_on: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_on: Option<IsoDate>,
}

/// Aggregate observations only. Keep recipient identifiers outside the record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PublicationMeasurement {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric", "kpi-definition"])))]
    pub definition: Option<PathRef>,
    pub period_start: IsoDate,
    pub period_end: IsoDate,
    pub value: Quantity,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence: PathRef,
}

/// One placement of an editorial work. Multiple outlets can link to the same
/// source work while keeping the actual release dates and measurements separate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Publication {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["publication-outlet"])))]
    pub outlet: PathRef,
    pub title: String,
    /// Open format vocabulary, for example essay, performance, lesson or issue.
    pub format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["knowledge-artefact", "content-asset", "video", "digital-product"])))]
    pub work: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "vendor", "entity"])))]
    pub contributors: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-use"])))]
    pub brand_uses: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["sponsorship"])))]
    pub sponsorship: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["revenue-stream"])))]
    pub revenue_stream: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["invoice-issued"])))]
    pub invoice: Option<PathRef>,
    /// No scheduled or actual release date means a draft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_for: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_on: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn_on: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub measurements: Vec<PublicationMeasurement>,
}

/// A dated, scoped definition. A distinct context may reuse the same term.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct KnowledgeTerm {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub term: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    pub language: String,
    pub context: String,
    pub definition: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role", "entity"])))]
    pub maintained_by: PathRef,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric", "kpi-definition", "knowledge-artefact", "sop", "runbook", "process-map", "training-module", "policy-doc", "meeting-record", "bdr"])))]
    pub sources: Vec<PathRef>,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_due: Option<IsoDate>,
    /// First day this meaning no longer applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_on: Option<IsoDate>,
}

/// A documented suspension. Open holds prevent completion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RetentionHold {
    pub placed_on: IsoDate,
    pub reason: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released_on: Option<IsoDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub release_evidence: Option<PathRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RetentionCompletion {
    pub completed_on: IsoDate,
    pub disposition: DispositionAction,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role", "vendor", "entity"])))]
    pub performed_by: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence: PathRef,
}

/// One retention clock for a defined batch in an asset. No subject names or
/// raw source data are required. Completion is evidence, never an instruction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RetentionAction {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["retention-schedule"])))]
    pub schedule: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["asset-inventory"])))]
    pub asset: PathRef,
    /// Opaque batch identifier scoped to this asset and schedule.
    pub batch: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["gdpr-processing-record"])))]
    pub processing_record: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["consent-record"])))]
    pub consent: Option<PathRef>,
    pub triggered_on: IsoDate,
    /// Nominal deadline before any suspensions.
    pub due_on: IsoDate,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holds: Vec<RetentionHold>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion: Option<RetentionCompletion>,
}

impl RetentionAction {
    /// Evaluate holds at a particular date, including historical snapshots.
    pub fn held_on(&self, day: &IsoDate) -> bool {
        self.holds.iter().any(|hold| {
            hold.placed_on.0 <= day.0 && hold.released_on.as_ref().is_none_or(|end| day.0 < end.0)
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum TargetDirection {
    AtLeast,
    AtMost,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ImpactTarget {
    pub direction: TargetDirection,
    pub value: Quantity,
    pub due_on: IsoDate,
}

/// A measured result in a declared boundary. Environmental, social and
/// economic indicators can be recorded without selecting a reporting regime.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ImpactObservation {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub indicator: String,
    pub boundary: String,
    pub period_start: IsoDate,
    pub period_end: IsoDate,
    pub value: Quantity,
    pub method: String,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role", "entity"])))]
    pub owner: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence: PathRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<ImpactTarget>,
    /// Comparable earlier observation, on the same measurement boundary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["impact-observation"])))]
    pub baseline: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["sustainability-disclosure"])))]
    pub disclosure: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric", "kpi-definition"])))]
    pub metric: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor"])))]
    pub supplier: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
}

impl ImpactObservation {
    /// Exact threshold comparison at observation time, independent of deadline.
    /// Absent or incompatible targets produce no result.
    pub fn target_met(&self) -> Option<bool> {
        let target = self.target.as_ref()?;
        let (a, b) = (&self.value, &target.value);
        if a.unit != b.unit || a.unit.trim().is_empty() || a.scale.max(b.scale) > MAX_SCALE {
            return None;
        }
        let actual = i128::from(a.units) * 10_i128.pow(b.scale.into());
        let goal = i128::from(b.units) * 10_i128.pow(a.scale.into());
        Some(match target.direction {
            TargetDirection::AtLeast => actual >= goal,
            TargetDirection::AtMost => actual <= goal,
        })
    }
}
