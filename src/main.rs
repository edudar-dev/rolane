//! `rolane` entry point: parses the command line and dispatches to handlers.

mod cli;
mod config;
mod diff;
mod forge;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "`status` prints reports from the next commit of #6"
    )
)]
mod output;
mod secrets;

use std::process::ExitCode;

use cli::{Cli, Command, RoleCommand};
use config::Config;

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
            RoleCommand::CoAuthor => return co_author(&args.role),
            RoleCommand::Gh(_) => "as <role> gh",
        },
    };
    Err(not_implemented(name))
}

fn co_author(role: &str) -> Result<(), String> {
    let path = config::default_path()?;
    let role = Config::load(&path)?
        .role(role)
        .map_err(|error| format!("{error} in {}", path.display()))?;
    println!("{}", role.co_author_trailer());
    Ok(())
}

fn not_implemented(command: &str) -> String {
    format!("`{command}` is not implemented yet (planned for v0.1)")
}
