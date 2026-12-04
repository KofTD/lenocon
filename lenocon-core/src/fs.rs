use std::{
    fs::{self, read_dir},
    path::{Path, PathBuf},
};

use crate::charge_type::ChargeType;
use crate::error::Error;

const POWER_SUPPLY_FOLDER: &str = "/sys/class/power_supply";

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

pub fn parse_charge_type(content: &str) -> Result<ChargeType, Error> {
    let current = content
        .split_whitespace()
        .find_map(|s| s.strip_prefix('[')?.strip_suffix(']'))
        .ok_or(Error::NoActiveChargeType)?;
    current.parse()
}

pub fn read_charge_type(path: &Path) -> Result<ChargeType, Error> {
    let content = fs::read_to_string(path)?;
    parse_charge_type(&content)
}
