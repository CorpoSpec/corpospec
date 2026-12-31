use clap::Parser;
use std::process::ExitCode;

fn main() -> ExitCode {
    match corpospec_tui::Options::parse().run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
