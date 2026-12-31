#[cfg(feature = "close")]
pub mod close;
pub mod collections;
pub mod config;
#[cfg(feature = "confirmations")]
pub mod confirmations;
pub mod coverage;
pub mod disclosure;
pub mod distributions;
pub mod error;
pub mod freshness;
pub mod generate;
pub mod imports;
pub mod inventory;
pub mod lifecycle;
pub mod links;
pub mod loader;
pub mod measures;
pub mod meetings;
pub mod pillars;
pub mod population;
mod private_html;
pub mod readiness;
pub mod register;
pub mod retention;
pub mod sessions;
pub mod stock;
pub mod subscriptions;
pub mod training;
pub mod transition;
pub mod trial_balance;
pub mod workforce;

#[cfg(test)]
mod testenv;

pub use error::{ReportError, ReportResult};
