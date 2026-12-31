use serde::{Deserialize, Serialize};

use crate::common::*;
use crate::ids::CompanyId;

/// Repository metadata declaring spec version and company identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Manifest {
    /// CorpoSpec specification version this repository conforms to
    /// (SemVer). Determines which schema set validates the files.
    pub corpospec_version: Semver,
    /// Stable, machine-readable company identifier. Lowercase,
    /// kebab- or snake-case, matches the repository's canonical slug
    /// (e.g. `harbor-roast`, `acme-corp`). Use the tenant-scoped `CompanyId`
    /// type for this slug. A `PathRef` identifies a record within the company.
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^[a-z0-9]+(?:[_-][a-z0-9]+)*$")))]
    pub company_id: CompanyId,
    /// Optional ISO 17442 Legal Entity Identifier assigned by an LOU.
    /// Required only for entities subject to regulatory LEI obligations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lei: Option<Lei>,
    /// Date the repository was initialised for this company.
    pub created: IsoDate,
    /// Independent version counter for this repository's content shape.
    /// Increment when consumers must re-read the full repository.
    pub schema_version: Semver,
    /// Pillars the repository currently maintains. Subset of the canonical
    /// fifteen-pillar CorpoSpec set. The optional governance/model record
    /// distinguishes planned, outsourced and inapplicable work.
    pub pillars: Vec<Pillar>,
    /// Local scope review for the declared pillars, at governance/model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["company-model"])))]
    pub operating_model: Option<PathRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub connected_repos: Vec<ConnectedRepo>,
}

/// A corpospec repository that this tenant has connected for
/// cross-repo PathRef resolution. External refs use `<alias>:<path>`
/// syntax (e.g. `ug:entity/company`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ConnectedRepo {
    pub alias: String,
    pub url: String,
    #[serde(default = "ConnectedRepo::default_corpospec_dir")]
    pub corpospec_dir: String,
    #[serde(default = "ConnectedRepo::default_branch")]
    pub branch: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sync: Option<crate::common::IsoDate>,
}
impl ConnectedRepo {
    fn default_corpospec_dir() -> String {
        ".corpospec".into()
    }
    fn default_branch() -> String {
        "main".into()
    }
}
