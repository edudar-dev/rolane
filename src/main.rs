//! `rolane` entry point: parses the command line and dispatches to handlers.

mod cli;
mod diff;

use std::process::ExitCode;

use cli::{Cli, Command, RoleCommand};

fn main() -> ExitCode {
    let cli = Cli::parse_from_env();
    match run(&cli.command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rolane: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: &Command) -> Result<(), String> {
    let name = match command {
        Command::Init(_) => "init",
        Command::Status(_) => "status",
        Command::As(args) => match &args.command {
            RoleCommand::SubmitReview(_) => "as <role> submit-review",
            RoleCommand::Threads(_) => "as <role> threads",
            RoleCommand::Reply(_) => "as <role> reply",
            RoleCommand::CoAuthor => "as <role> co-author",
            RoleCommand::Gh(_) => "as <role> gh",
        },
    };
    Err(not_implemented(name))
}

fn not_implemented(command: &str) -> String {
    format!("`{command}` is not implemented yet (planned for v0.1)")
}
