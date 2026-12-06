use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("battery folder was not found")]
    BatteryNotFound,

    #[error("charge types are not supported by battery")]
    ChargeTypeIsUnsupported,

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("no active charge type found")]
    NoActiveChargeType,

    #[error("several active charge types found")]
    MultipleActiveChargeTypes,

    #[error("unknown charge type: {0}")]
    UnknownChargeType(String),

    #[error("charge type {0} is not currently offered by the battery")]
    ChargeTypeUnavailable(String),
}
