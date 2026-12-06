use std::{fmt::Display, str::FromStr};

use crate::error::Error;

/// A battery charging mode, as exposed by the Lenovo `charge_types` sysfs attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeType {
    Fast,
    Standard,
    LongLife,
}

impl ChargeType {
    /// Every mode this program knows about.
    pub const ALL: [ChargeType; 3] = [Self::Fast, Self::Standard, Self::LongLife];

    /// Exact token used by the sysfs `charge_types` attribute.
    pub const fn as_sysfs_str(self) -> &'static str {
        match self {
            Self::Fast => "Fast",
            Self::Standard => "Standard",
            Self::LongLife => "Long_Life",
        }
    }

    /// Argument accepted by the `lenocon change` command.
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

    /// Parse the command-line form of a charge type (case-insensitive).
    pub fn from_cli_arg(value: &str) -> Option<Self> {
        let value = value.trim();
        Self::ALL
            .into_iter()
            .find(|charge_type| charge_type.as_cli_arg().eq_ignore_ascii_case(value))
    }
}

impl FromStr for ChargeType {
    type Err = Error;

    /// Parses the exact sysfs token (see [`ChargeType::as_sysfs_str`]).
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sysfs_round_trip() {
        for charge_type in ChargeType::ALL {
            let parsed: ChargeType = charge_type.as_sysfs_str().parse().unwrap();
            assert_eq!(parsed, charge_type);
        }
    }

    #[test]
    fn cli_round_trip() {
        for charge_type in ChargeType::ALL {
            let parsed = ChargeType::from_cli_arg(charge_type.as_cli_arg()).unwrap();
            assert_eq!(parsed, charge_type);
        }
        assert_eq!(
            ChargeType::from_cli_arg(" LONG-LIFE "),
            Some(ChargeType::LongLife)
        );
        assert_eq!(ChargeType::from_cli_arg("Fast"), Some(ChargeType::Fast));
        assert_eq!(ChargeType::from_cli_arg("standard mode"), None);
        assert_eq!(ChargeType::from_cli_arg("turbo"), None);
    }

    #[test]
    fn unknown_sysfs_token() {
        let error = "Quiet".parse::<ChargeType>().unwrap_err();
        assert!(matches!(error, Error::UnknownChargeType(value) if value == "Quiet"));
    }
}
