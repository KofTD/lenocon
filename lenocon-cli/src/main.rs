use clap::Parser;
use clap::Subcommand;

use lenocon_core::{Battery, ChargeType};

#[derive(Parser)]
#[command(version, about)]
struct Args {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// change charge type mode
    Change {
        #[arg(value_enum)]
        charge_type: ChargeType,
    },
    /// check conservation mode status
    Status,
}

fn main() {
    let args = Args::parse();

    let mut battery = match Battery::new() {
        Ok(battery) => battery,
        Err(err) => {
            println!("{}", err);
            return;
        }
    };
    match args.command {
        Commands::Change { charge_type } => {
            match battery.change_charge_type(charge_type) {
                Ok(_) => println!("Charge type set to {}", charge_type),
                Err(err) => println!("{}", err),
            };
        }
        Commands::Status => {
            println!("Charge type is {}", battery.charge_type());
        }
    };
}
