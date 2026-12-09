//! `rolane` entry point: parses the command line and dispatches to handlers.

mod cli;
mod config;
mod diff;
mod forge;
mod gh;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "`reply` reads its body with this in the next commit of #6"
    )
)]
mod input;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "`threads` and `reply` print with these in the next commit of #6"
    )
)]
mod output;
mod secrets;
mod status;

use std::ffi::OsString;
use std::process::ExitCode;

use cli::{Cli, Command, RoleCommand, StatusArgs};
use config::{Config, DetectedRepo, detect_repo};
use forge::{Access, Forge};

fn main() -> ExitCode {
    let cli = Cli::parse_from_env();
    match run(&cli.command) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("rolane: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: &Command) -> Result<ExitCode, String> {
    let name = match command {
        Command::Init(_) => "init",
        Command::Status(args) => return status(args),
        Command::As(args) => match &args.command {
            RoleCommand::SubmitReview(_) => "as <role> submit-review",
            RoleCommand::Threads(_) => "as <role> threads",
            RoleCommand::Reply(_) => "as <role> reply",
            RoleCommand::CoAuthor => return co_author(&args.role).map(|()| ExitCode::SUCCESS),
            RoleCommand::Gh(gh_args) => return gh(&args.role, &gh_args.args),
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

/// Runs `gh` as the role, on the repository `origin` points at (D7, D11).
fn gh(role_name: &str, args: &[OsString]) -> Result<ExitCode, String> {
    let path = config::default_path()?;
    let role = Config::load(&path)?
        .role(role_name)
        .map_err(|error| format!("{error} in {}", path.display()))?;
    let repo = detect_repo(None).and_then(DetectedRepo::for_github)?;
    // Only a confirmed missing installation falls back; every error stops here (D11).
    let access = forge::connect(role_name, &role)?.access(&repo)?;
    if matches!(access, Access::NotInstalled) {
        eprintln!("rolane: {}", gh::fallback_notice(role_name, &repo));
    }
    gh::run(gh::command(&access, args))
}

/// Prints the report, and fails when any role has an error (D11).
fn status(args: &StatusArgs) -> Result<ExitCode, String> {
    let path = config::default_path()?;
    let config = Config::load(&path)?;
    let detected = detect_repo(args.repo.as_deref()).and_then(DetectedRepo::for_github);
    // A wrong `--repo` is a mistake to fix; a directory without a usable origin only
    // leaves the installation checks out.
    if args.repo.is_some()
        && let Err(error) = &detected
    {
        return Err(error.clone());
    }
    let repo = detected.as_ref().map_err(String::as_str);
    let report = status::check_roles(&config, repo, forge::connect)
        .map_err(|error| format!("{error} in {}", path.display()))?;
    let text = if args.json {
        output::status_json(&report)?
    } else {
        output::status_text(&report)
    };
    println!("{}", text.trim_end());
    Ok(if report.has_errors() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn not_implemented(command: &str) -> String {
    format!("`{command}` is not implemented yet (planned for v0.1)")
}
