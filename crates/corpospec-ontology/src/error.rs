use thiserror::Error;

#[derive(Error, Debug)]
pub enum OntologyError {
    #[error("Missing required financial data: {field}")]
    MissingFinancialData { field: String },

    #[error("Missing equity data: {field}")]
    MissingEquityData { field: String },

    #[error("Invalid assumption: {0}")]
    InvalidAssumption(String),

    #[error("Computation error: {0}")]
    Computation(String),

    #[error(
        "new_option_pool_pct must be in [0.0, 1.0); got {pct}. \
         A value of 1.0 makes the post-money pool denominator zero; values \
         outside [0.0, 1.0) are not a valid pool target."
    )]
    OptionPoolPctOutOfRange { pct: f64 },

    #[error(
        "overlapping cap-table inputs: founder_shares ({founder}) + option_pool_shares ({option_pool}) \
         must not exceed total_outstanding ({total_outstanding}). \
         option_pool_shares already counts toward total_outstanding; passing them again double-counts."
    )]
    OverlappingInputs {
        founder: u64,
        option_pool: u64,
        total_outstanding: u64,
    },
}
