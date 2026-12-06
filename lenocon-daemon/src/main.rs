use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ksni::TrayMethods;
use lenocon_core::ChargeType;
use log::{error, info};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::mpsc;
use tokio::time::interval;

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

    let (tx, mut rx) = mpsc::unbounded_channel();
    let tray = LenoconTray::new(config.clone(), tx);
    let handle = match tray.spawn().await {
        Ok(handle) => handle,
        Err(error) => {
            error!("Failed to start the system tray icon: {error}");
            return;
        }
    };

    let mut sigterm = match signal(SignalKind::terminate()) {
        Ok(stream) => stream,
        Err(error) => {
            error!("Failed to listen for SIGTERM: {error}");
            return;
        }
    };
    let mut sigint = match signal(SignalKind::interrupt()) {
        Ok(stream) => stream,
        Err(error) => {
            error!("Failed to listen for SIGINT: {error}");
            return;
        }
    };

    let mut ticker = interval(Duration::from_secs(config.poll_interval_secs));

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                if let Some(Some(message)) =
                    handle.update(|tray: &mut LenoconTray| tray.poll()).await
                {
                    info!("{message}");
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
                }
                Some(TrayEvent::Quit) | None => break,
            },
            _ = sigterm.recv() => {
                info!("Received SIGTERM, shutting down");
                break;
            }
            _ = sigint.recv() => {
                info!("Received SIGINT, shutting down");
                break;
            }
        }
    }

    handle.shutdown().await;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_binaries_from_path() {
        let resolved = resolve_binary("sh").expect("`sh` should be found in PATH");
        assert!(resolved.is_absolute());
    }

    #[test]
    fn passes_through_explicit_paths() {
        assert_eq!(
            resolve_binary("/usr/bin/lenocon").unwrap(),
            PathBuf::from("/usr/bin/lenocon")
        );
        assert_eq!(
            resolve_binary("./lenocon").unwrap(),
            PathBuf::from("./lenocon")
        );
    }

    #[test]
    fn missing_binary_reports_error() {
        let error = resolve_binary("definitely-not-a-real-binary-9f3a").unwrap_err();
        assert!(error.contains("could not find"));
    }
}
