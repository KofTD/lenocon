use std::{
    fs::{self, read_dir},
    path::{Path, PathBuf},
};

use crate::charge_type::ChargeType;
use crate::error::Error;

const POWER_SUPPLY_FOLDER: &str = "/sys/class/power_supply";

/// Result of parsing a `charge_types` sysfs attribute.
#[derive(Debug, PartialEq, Eq)]
pub struct ChargeTypeState {
    /// Every mode the battery currently advertises, in sysfs order.
    pub supported: Vec<ChargeType>,
    /// The mode the battery has active (the `[Brackets]` entry).
    pub current: ChargeType,
}

pub fn detect_battery() -> Result<PathBuf, Error> {
    for entry in read_dir(POWER_SUPPLY_FOLDER)? {
        let path = entry?.path();
        if fs::read_to_string(path.join("type")).is_ok_and(|value| value.trim() == "Battery") {
            return Ok(path);
        }
    }
    Err(Error::BatteryNotFound)
}

pub fn get_charge_types_file() -> Result<PathBuf, Error> {
    let path = detect_battery()?.join("charge_types");
    if path.try_exists()? {
        Ok(path)
    } else {
        Err(Error::ChargeTypeIsUnsupported)
    }
}

/// Parses attribute content like `Fast [Standard] Long_Life`.
///
/// Tokens are matched exactly, de-duplicated and kept in sysfs order; the
/// bracketed token is the active mode and may appear instead of, not in
/// addition to, a plain entry. An attribute with no (or several) bracketed
/// tokens is considered malformed.
pub fn parse_charge_types(content: &str) -> Result<ChargeTypeState, Error> {
    let mut supported: Vec<ChargeType> = Vec::new();
    let mut current: Option<ChargeType> = None;

    for token in content.split_whitespace() {
        let (charge_type, active) = match token.strip_prefix('[') {
            Some(inner) => {
                let name = inner.strip_suffix(']').ok_or(Error::NoActiveChargeType)?;
                (name.parse()?, true)
            }
            None => (token.parse()?, false),
        };
        if !supported.contains(&charge_type) {
            supported.push(charge_type);
        }
        if active {
            if current.is_some() {
                return Err(Error::MultipleActiveChargeTypes);
            }
            current = Some(charge_type);
        }
    }

    let current = current.ok_or(Error::NoActiveChargeType)?;
    Ok(ChargeTypeState { supported, current })
}

pub fn read_charge_types(path: &Path) -> Result<ChargeTypeState, Error> {
    let content = fs::read_to_string(path)?;
    parse_charge_types(&content)
}

#[cfg(test)]
mod tests {
    use super::*;

    use ChargeType::{Fast, LongLife, Standard};

    #[test]
    fn parses_supported_and_active() {
        let state = parse_charge_types("Fast [Standard] Long_Life\n").unwrap();
        assert_eq!(state.supported, vec![Fast, Standard, LongLife]);
        assert_eq!(state.current, Standard);
    }

    #[test]
    fn handles_newlines_and_duplicates() {
        let state = parse_charge_types("Fast [Standard]\nFast\tLong_Life").unwrap();
        assert_eq!(state.supported, vec![Fast, Standard, LongLife]);
        assert_eq!(state.current, Standard);
    }

    #[test]
    fn empty_input() {
        assert!(matches!(
            parse_charge_types(""),
            Err(Error::NoActiveChargeType)
        ));
    }

    #[test]
    fn bracketed_token_alone_is_a_supported_mode() {
        // Real firmware lists the active mode only in brackets.
        let state = parse_charge_types("Fast [Standard] Long_Life").unwrap();
        assert!(state.supported.contains(&Standard));
        let state = parse_charge_types("Fast Long_Life [Standard]").unwrap();
        assert_eq!(state.supported, vec![Fast, LongLife, Standard]);
        assert_eq!(state.current, Standard);
    }

    #[test]
    fn multiple_bracketed_entries_is_malformed() {
        assert!(matches!(
            parse_charge_types("[Fast] [Standard]"),
            Err(Error::MultipleActiveChargeTypes)
        ));
    }

    #[test]
    fn unknown_token_propagates_error() {
        let error = parse_charge_types("Fast [Quiet]").unwrap_err();
        assert!(matches!(error, Error::UnknownChargeType(value) if value == "Quiet"));
    }
}
