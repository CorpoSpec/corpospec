//! Validation layers: the seven passes that, together, make up a full
//! CorpoSpec validation run. Each layer lives in its own submodule and
//! returns diagnostic strings (Layer 7 returns typed insights) which
//! the runner assembles into a [`crate::runner::ValidationReport`].
//!
//! Layer functions take tailored argument lists because the runner
//! hands each one the minimum subset of inputs it needs (some take
//! parsed YAML, some take the raw file list, some take the data root).
//! The runner calls each `layerN_*` free function directly.

mod associations;
pub mod bdr_completeness;
mod capital;
mod commerce;
pub mod company_completeness;
mod continuity;
pub mod cross_references;
mod delivery;
mod demand;
pub mod disclosure;
pub mod distributions;
pub mod domain_consistency;
pub mod foundation;
pub mod ledger;
mod legal;
mod meetings;
mod organization;
mod portfolio;
mod privacy;
pub mod scalar_style;
pub mod schema_validation;
pub mod sessions;
mod stewardship;
pub mod subscriptions;
pub mod training;
pub mod transition;
mod workforce;
pub mod workforce_entry;
pub mod yaml_syntax;

pub use bdr_completeness::layer5_bdr_completeness;
pub use commerce::collections;
pub use commerce::metric_observation_coverage;
pub use commerce::stock;
pub use company_completeness::layer7_company_completeness;
pub use cross_references::layer3_cross_references;
pub use demand::cohort as validate_cohort;
pub use domain_consistency::layer4_domain_consistency;
pub use scalar_style::layer6_scalar_style;
pub use schema_validation::layer2_schema_validation;
pub use yaml_syntax::layer1_yaml_syntax;
