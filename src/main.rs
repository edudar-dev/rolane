//! `rolane` entry point: parses the command line and dispatches to handlers.

use std::process::ExitCode;

use rolane::cli::Cli;

fn main() -> ExitCode {
    let cli = Cli::parse_from_env();
    match rolane::run(&cli.command) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("rolane: {message}");
            ExitCode::FAILURE
        }
    }
}
