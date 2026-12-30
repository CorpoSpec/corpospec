//! Career ladder
//!
//! A Ladder is an ordered sequence of Levels for a job-family. Each
//! Level lists scope expectations + required skills + comp-band
//! reference. Levels feed promotion calibration (performance_review.rs)
//! and EU 2023/970 Art. 4 — pay-structure transparency requires
//! objective gender-neutral criteria for grouping workers performing
//! work of equal value.

use serde::{Deserialize, Serialize};

use crate::common::*;
use crate::skill_framework::ProficiencyLevel;

/// Required-skill rule for a level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SkillRequirement {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["skill"])))]
    pub skill: PathRef,
    pub minimum: ProficiencyLevel,
}

/// One level in a ladder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LadderLevel {
    /// Ordinal — strictly ascending within the ladder.
    pub ordinal: i32,
    pub title: String,
    pub scope: String,
    pub required_skills: Vec<SkillRequirement>,
    /// Years-in-role expectations (rough guide).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typical_yir: Option<f64>,
    /// PathRef to the role whose `compensation_band` defines this level's
    /// pay band. The band lives on the role (DRY); the level maps to it
    /// rather than duplicating the band inline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub comp_band_ref: Option<PathRef>,
}

/// Career ladder for a job-family.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CareerLadder {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub name: String,
    /// PathRef into the related skill_family (e.g. Engineering).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["skill"])))]
    pub skill_family_ref: Option<PathRef>,
    pub levels: Vec<LadderLevel>,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
}

impl CareerLadder {
    /// Whether levels are strictly ascending ordinals (an invariant the
    /// schema should enforce).
    pub fn levels_strictly_ascending(&self) -> bool {
        self.levels.windows(2).all(|w| w[0].ordinal < w[1].ordinal)
    }

    /// Find a level by ordinal.
    pub fn level(&self, ordinal: i32) -> Option<&LadderLevel> {
        self.levels.iter().find(|l| l.ordinal == ordinal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ladder() -> CareerLadder {
        CareerLadder {
            id: PathRef("people/ladders/design".into()),
            entity: PathRef("entity/sample-entity".into()),
            name: "Design".into(),
            skill_family_ref: None,
            levels: vec![
                LadderLevel {
                    ordinal: 1,
                    title: "Designer".into(),
                    scope: "Designs individual screens.".into(),
                    required_skills: vec![],
                    typical_yir: Some(2.0),
                    comp_band_ref: None,
                },
                LadderLevel {
                    ordinal: 2,
                    title: "Senior Designer".into(),
                    scope: "Reviews work across a product.".into(),
                    required_skills: vec![SkillRequirement {
                        skill: PathRef("people/skills/design".into()),
                        minimum: ProficiencyLevel::Competent,
                    }],
                    typical_yir: Some(3.0),
                    comp_band_ref: None,
                },
                LadderLevel {
                    ordinal: 3,
                    title: "Staff Designer".into(),
                    scope: "Coordinates several design teams.".into(),
                    required_skills: vec![SkillRequirement {
                        skill: PathRef("people/skills/design".into()),
                        minimum: ProficiencyLevel::Proficient,
                    }],
                    typical_yir: Some(4.0),
                    comp_band_ref: None,
                },
            ],
            effective_from: IsoDate("2026-01-01".into()),
            effective_to: None,
        }
    }

    #[test]
    fn ladder_strictly_ascending() {
        let l = sample_ladder();
        assert!(l.levels_strictly_ascending());
    }

    #[test]
    fn ladder_detects_non_ascending() {
        let mut l = sample_ladder();
        l.levels[2].ordinal = 2; // duplicates level 2
        assert!(!l.levels_strictly_ascending());
    }

    #[test]
    fn level_lookup_by_ordinal() {
        let l = sample_ladder();
        assert_eq!(l.level(2).unwrap().title, "Senior Designer");
        assert!(l.level(99).is_none());
    }
}
