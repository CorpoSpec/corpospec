//! Skill framework + per-person proficiency map
//!
//! Skills are organised under a five-level Dreyfus model (Novice →
//! Expert). Each Skill belongs to a Family (Engineering, Product,
//! Design, GTM, etc.) and contributes to one or more career-ladder
//! requirements (career_ladder.rs). ISO 30414 §3 (workforce
//! competencies) maps onto this structure.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Skill family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SkillFamily {
    Engineering,
    Product,
    Design,
    DataAndAi,
    Security,
    GoToMarket,
    Operations,
    Finance,
    Legal,
    People,
    Leadership,
    Other,
}

/// Five-level Dreyfus proficiency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ProficiencyLevel {
    Novice,
    AdvancedBeginner,
    Competent,
    Proficient,
    Expert,
}

/// One skill in the framework.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Skill {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub family: SkillFamily,
    pub name: String,
    pub description: String,
    /// PathRefs to training_module records that build this skill.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["training-module"])))]
    pub training_refs: Vec<PathRef>,
}

/// Per-person proficiency assertion (self-attested or manager-attested).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SkillProficiency {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["skill"])))]
    pub skill: PathRef,
    pub level: ProficiencyLevel,
    /// Who attested (self / manager / both).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub attested_by: PathRef,
    pub attested_on: IsoDate,
    /// PathRef into evidence (certificate, project artefact).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence_ref: Option<PathRef>,
}

/// Per-person skill profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SkillProfile {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    pub proficiencies: Vec<SkillProficiency>,
    pub last_reviewed: IsoDate,
}

impl SkillProfile {
    /// Whether the person has at least the given proficiency in a skill.
    pub fn has_at_least(&self, skill: &PathRef, level: ProficiencyLevel) -> bool {
        self.proficiencies
            .iter()
            .any(|p| p.skill == *skill && p.level >= level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proficiency_orderable() {
        assert!(ProficiencyLevel::Expert > ProficiencyLevel::Novice);
        assert!(ProficiencyLevel::Competent < ProficiencyLevel::Proficient);
    }

    #[test]
    fn profile_roundtrip_and_has_at_least() {
        let profile = SkillProfile {
            id: PathRef("people/skills/profiles/member".into()),
            person: PathRef("people/team/member".into()),
            proficiencies: vec![SkillProficiency {
                skill: PathRef("people/skills/design".into()),
                level: ProficiencyLevel::Proficient,
                attested_by: PathRef("people/team/member".into()),
                attested_on: IsoDate("2026-05-01".into()),
                evidence_ref: None,
            }],
            last_reviewed: IsoDate("2026-05-01".into()),
        };
        let r = PathRef("people/skills/design".into());
        assert!(profile.has_at_least(&r, ProficiencyLevel::Competent));
        assert!(profile.has_at_least(&r, ProficiencyLevel::Proficient));
        assert!(!profile.has_at_least(&r, ProficiencyLevel::Expert));
        let json = serde_json::to_string(&profile).unwrap();
        let parsed: SkillProfile = serde_json::from_str(&json).unwrap();
        assert_eq!(profile, parsed);
    }
}
