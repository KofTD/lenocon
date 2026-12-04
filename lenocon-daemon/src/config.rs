use std::env;
use std::path::PathBuf;

use lenocon_core::ChargeType;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    pub fast_icon_name: String,
    pub standard_icon_name: String,
    pub long_life_icon_name: String,
    pub unavailable_icon_name: String,
    pub lenocon_binary: String,
    pub poll_interval_secs: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            fast_icon_name: String::from("battery-full-charging"),
            standard_icon_name: String::from("battery-100"),
            long_life_icon_name: String::from("battery"),
            unavailable_icon_name: String::from("battery-missing"),
            lenocon_binary: String::from("lenocon"),
            poll_interval_secs: 3,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("could not determine the configuration directory (set XDG_CONFIG_HOME or HOME)")]
    ConfigDirectoryUnavailable,
    #[error("failed to read configuration: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to parse configuration TOML: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("invalid configuration: {0}")]
    Invalid(String),
}

impl Config {
    pub fn load() -> Result<Self, ConfigError> {
        let path = config_file_path()?;
        let contents = match std::fs::read_to_string(path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(error.into()),
        };
        let config: Self = toml::from_str(&contents)?;
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<(), ConfigError> {
        for (name, value) in [
            ("fast_icon_name", &self.fast_icon_name),
            ("standard_icon_name", &self.standard_icon_name),
            ("long_life_icon_name", &self.long_life_icon_name),
            ("unavailable_icon_name", &self.unavailable_icon_name),
            ("lenocon_binary", &self.lenocon_binary),
        ] {
            if value.trim().is_empty() {
                return Err(ConfigError::Invalid(format!("`{name}` must not be empty")));
            }
        }
        if self.poll_interval_secs == 0 {
            return Err(ConfigError::Invalid(
                "`poll_interval_secs` must be at least 1".into(),
            ));
        }
        Ok(())
    }

    pub fn icon_for(&self, charge_type: Option<ChargeType>) -> &str {
        match charge_type {
            Some(ChargeType::Fast) => &self.fast_icon_name,
            Some(ChargeType::Standard) => &self.standard_icon_name,
            Some(ChargeType::LongLife) => &self.long_life_icon_name,
            None => &self.unavailable_icon_name,
        }
    }
}

fn config_file_path() -> Result<PathBuf, ConfigError> {
    let config_dir = if let Some(path) = env::var_os("XDG_CONFIG_HOME") {
        PathBuf::from(path)
    } else if let Some(home) = env::var_os("HOME") {
        PathBuf::from(home).join(".config")
    } else {
        return Err(ConfigError::ConfigDirectoryUnavailable);
    };
    Ok(config_dir.join("lenocon-daemon").join("config.toml"))
}
