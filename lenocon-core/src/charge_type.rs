use std::{fmt::Display, str::FromStr};

use crate::error::Error;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChargeType {
    Fast,
    LongLife,
    Standard,
}

impl ChargeType {
    /// Exact value accepted by the sysfs `charge_types` attribute.
    pub const fn as_sysfs_str(self) -> &'static str {
        match self {
            Self::Fast => "Fast",
            Self::Standard => "Standard",
            Self::LongLife => "Long_Life",
        }
    }

    /// Value accepted by the `lenocon change` command.
    pub const fn as_cli_arg(self) -> &'static str {
        match self {
            Self::Fast => "fast",
            Self::Standard => "standard",
            Self::LongLife => "long-life",
        }
    }

    /// Human-readable label for user interfaces.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fast => "Fast",
            Self::Standard => "Standard",
            Self::LongLife => "Long Life",
        }
    }
}

impl FromStr for ChargeType {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim() {
            "Fast" => Ok(Self::Fast),
            "Standard" => Ok(Self::Standard),
            "Long_Life" => Ok(Self::LongLife),
            other => Err(Error::UnknownChargeType(other.to_owned())),
        }
    }
}

impl Display for ChargeType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label())
    }
}
