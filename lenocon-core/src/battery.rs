use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

use crate::charge_type::ChargeType;
use crate::error::Error;
use crate::fs;

pub struct Battery {
    mode: ChargeType,
    supported: Vec<ChargeType>,
    charge_types_file: PathBuf,
}

impl Battery {
    pub fn new() -> Result<Self, Error> {
        let charge_types_file = fs::get_charge_types_file()?;
        let state = fs::read_charge_types(&charge_types_file)?;
        Ok(Self {
            mode: state.current,
            supported: state.supported,
            charge_types_file,
        })
    }

    /// Re-reads the sysfs attribute, refreshing both current and supported modes.
    pub fn update(&mut self) -> Result<(), Error> {
        let state = fs::read_charge_types(&self.charge_types_file)?;
        self.mode = state.current;
        self.supported = state.supported;
        Ok(())
    }

    pub fn charge_type(&self) -> ChargeType {
        self.mode
    }

    /// Modes the battery advertises right now, in sysfs order.
    pub fn supported(&self) -> &[ChargeType] {
        &self.supported
    }

    pub fn change_charge_type(&mut self, charge_type: ChargeType) -> Result<(), Error> {
        if !self.supported.contains(&charge_type) {
            return Err(Error::ChargeTypeUnavailable(charge_type.label().to_owned()));
        }
        let mut file = OpenOptions::new()
            .write(true)
            .open(&self.charge_types_file)?;
        file.write_all(charge_type.as_sysfs_str().as_bytes())?;
        self.mode = charge_type;
        Ok(())
    }
}
