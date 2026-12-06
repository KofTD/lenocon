use std::process::ExitCode;

use clap::{Parser, Subcommand};

use lenocon_core::{Battery, ChargeType};

#[derive(Parser)]
#[command(version, about)]
struct Args {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Print the current and supported charge types
    Status,
    /// Set the battery charge type
    Change {
        #[arg(value_parser = parse_charge_type, value_name = "MODE")]
        charge_type: ChargeType,
    },
}

fn parse_charge_type(value: &str) -> Result<ChargeType, String> {
    ChargeType::from_cli_arg(value).ok_or_else(|| {
        let modes = ChargeType::ALL
            .iter()
            .map(|c| c.as_cli_arg())
            .collect::<Vec<_>>()
            .join(", ");
        format!("unknown charge type `{value}` (supported: {modes})")
    })
}

fn main() -> ExitCode {
    let args = Args::parse();

    let mut battery = match Battery::new() {
        Ok(battery) => battery,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };

    match args.command {
        Commands::Status => {
            println!("Current charge type: {}", battery.charge_type());
            let supported = battery
                .supported()
                .iter()
                .map(|c| format!("{} ({})", c.label(), c.as_cli_arg()))
                .collect::<Vec<_>>()
                .join(", ");
            println!("Supported charge types: {supported}");
        }
        Commands::Change { charge_type } => {
            if let Err(err) = battery.change_charge_type(charge_type) {
                eprintln!("error: {err}");
                return ExitCode::FAILURE;
            }
            println!("Charge type set to {charge_type}");
        }
    }

    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_args_case_insensitively() {
        assert_eq!(parse_charge_type("fast").unwrap(), ChargeType::Fast);
        assert_eq!(
            parse_charge_type("LONG-LIFE").unwrap(),
            ChargeType::LongLife
        );
    }

    #[test]
    fn rejects_unknown_args_with_hint() {
        let error = parse_charge_type("turbo").unwrap_err();
        assert!(error.contains("fast, standard, long-life"));
    }
}
