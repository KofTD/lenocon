use std::env;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use simplelog::{Config, LevelFilter, WriteLogger};

const LOG_RETENTION: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const MAX_LOG_SIZE: u64 = 5 * 1024 * 1024;

pub fn configure_logger() -> io::Result<()> {
    let path = log_file_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let metadata = fs::metadata(&path).ok();
    let too_old = metadata
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age > LOG_RETENTION);
    let too_large = metadata.as_ref().is_some_and(|m| m.len() > MAX_LOG_SIZE);

    let mut options = OpenOptions::new();
    options.create(true).write(true);
    if too_old || too_large {
        options.truncate(true);
    } else {
        options.append(true);
    }

    let file = options.open(path)?;
    WriteLogger::init(LevelFilter::Info, Config::default(), file).map_err(io::Error::other)
}

fn log_file_path() -> io::Result<PathBuf> {
    let state_dir = if let Some(path) = env::var_os("XDG_STATE_HOME") {
        PathBuf::from(path)
    } else if let Some(home) = env::var_os("HOME") {
        PathBuf::from(home).join(".local").join("state")
    } else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "neither XDG_STATE_HOME nor HOME is set",
        ));
    };
    Ok(state_dir.join("lenocon-daemon").join("lenocon-daemon.log"))
}
