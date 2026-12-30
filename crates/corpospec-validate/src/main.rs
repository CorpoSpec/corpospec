use clap::Parser;
use colored::Colorize;
use std::process::ExitCode;

use corpospec_validate::runner::{Cli, run};

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(success) => {
            if success {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("{}: {:#}", "Fatal".red().bold(), e);
            ExitCode::from(2)
        }
    }
}
