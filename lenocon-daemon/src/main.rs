use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ksni::TrayMethods;
use lenocon_core::{Battery, ChargeType};
use log::{error, info};
use tokio::sync::mpsc;
use tokio::time::sleep;

use lenocon_daemon::config::Config;
use lenocon_daemon::logging::configure_logger;
use lenocon_daemon::tray::{LenoconTray, TrayEvent};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Err(error) = configure_logger() {
        eprintln!("Failed to initialize logging: {error}");
    }

    let config = Config::load().unwrap_or_else(|error| {
        error!("Failed to load configuration: {error}; using defaults");
        Config::default()
    });

    let poll_interval = Duration::from_secs(config.poll_interval_secs);

    let (tx, mut rx) = mpsc::unbounded_channel();
    let tray = LenoconTray::new(config.clone(), tx);
    let handle = match tray.spawn().await {
        Ok(handle) => handle,
        Err(error) => {
            error!("Failed to start the system tray icon: {error}");
            return;
        }
    };

    let mut battery = Battery::new()
        .inspect_err(|error| {
            error!("Failed to detect battery at startup: {error}");
        })
        .ok();
    let mut previous_charge_type = battery.as_ref().map(Battery::charge_type);

    loop {
        tokio::select! {
            _ = sleep(poll_interval) => {
                let still_alive = battery
                    .as_mut()
                    .map(|battery| match battery.update() {
                        Ok(()) => true,
                        Err(error) => {
                            error!("Failed to read battery charge type: {error}");
                            false
                        }
                    })
                    .unwrap_or(false);

                if !still_alive {
                    battery = match Battery::new() {
                        Ok(battery) => Some(battery),
                        Err(error) => {
                            error!("Battery is still unavailable: {error}");
                            None
                        }
                    };
                }

                let current_charge_type = battery.as_ref().map(Battery::charge_type);
                if current_charge_type != previous_charge_type {
                    handle
                        .update(|tray: &mut LenoconTray| tray.update_status())
                        .await;
                    match current_charge_type {
                        Some(charge_type) => {
                            info!("Battery charge type changed to {}", charge_type.label())
                        }
                        None => info!("Battery charge type is unavailable"),
                    }
                    previous_charge_type = current_charge_type;
                }
            }
            event = rx.recv() => match event {
                Some(TrayEvent::ChangeChargeType(charge_type)) => {
                    let binary = config.lenocon_binary.clone();
                    let result = tokio::task::spawn_blocking(move || {
                        run_pkexec(&binary, charge_type)
                    })
                    .await;

                    let error_message = match result {
                        Ok(Ok(())) => {
                            info!("Charge type changed to {}", charge_type.label());
                            None
                        }
                        Ok(Err(message)) => {
                            error!("{message}");
                            Some(message)
                        }
                        Err(join_error) => {
                            let message = format!("pkexec task failed: {join_error}");
                            error!("{message}");
                            Some(message)
                        }
                    };

                    handle
                        .update(move |tray: &mut LenoconTray| tray.finish_change(error_message))
                        .await;

                    battery = Battery::new().ok();
                    previous_charge_type = battery.as_ref().map(Battery::charge_type);
                }
                Some(TrayEvent::Quit) | None => break,
            },
        }
    }
}

fn resolve_binary(name: &str) -> Result<PathBuf, String> {
    let path = Path::new(name);
    if path.is_absolute() || path.components().count() > 1 {
        return Ok(path.to_path_buf());
    }

    let path_var = env::var_os("PATH").ok_or_else(|| "PATH is not set".to_owned())?;
    env::split_paths(&path_var)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| format!("could not find `{name}` in PATH"))
}

fn run_pkexec(binary: &str, charge_type: ChargeType) -> Result<(), String> {
    let resolved = resolve_binary(binary)?;
    let output = Command::new("pkexec")
        .arg(&resolved)
        .args(["change", charge_type.as_cli_arg()])
        .output()
        .map_err(|error| format!("failed to start pkexec: {error}"))?;

    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stderr = stderr.trim();
    if stderr.is_empty() {
        Err(format!("pkexec exited with {}", output.status))
    } else {
        Err(format!("pkexec failed ({}): {}", output.status, stderr))
    }
}
