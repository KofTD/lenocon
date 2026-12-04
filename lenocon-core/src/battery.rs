use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

use crate::charge_type::ChargeType;
use crate::error::Error;
use crate::fs;

pub struct Battery {
    mode: ChargeType,
    charge_types_file: PathBuf,
}

impl Battery {
    pub fn new() -> Result<Self, Error> {
        let charge_types_file = fs::get_charge_types_file()?;
        let mode = fs::read_charge_type(&charge_types_file)?;
        Ok(Self {
            mode,
            charge_types_file,
        })
    }

    pub fn update(&mut self) -> Result<(), Error> {
        self.mode = fs::read_charge_type(&self.charge_types_file)?;
        Ok(())
    }

    pub fn charge_type(&self) -> ChargeType {
        self.mode
    }

    pub fn change_charge_type(&mut self, charge_type: ChargeType) -> Result<(), Error> {
        let mut file = OpenOptions::new()
            .write(true)
            .open(&self.charge_types_file)?;
        file.write_all(charge_type.as_sysfs_str().as_bytes())?;
        self.mode = charge_type;
        Ok(())
    }
}
