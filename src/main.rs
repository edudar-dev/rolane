//! `rolane` entry point: parses the command line and dispatches to handlers.

mod cli;
#[cfg(test)]
#[path = "cli/tests.rs"]
mod cli_tests;
mod config;
#[cfg(test)]
#[path = "config/tests.rs"]
mod config_tests;
mod diff;
#[cfg(test)]
#[path = "diff/tests.rs"]
mod diff_tests;
mod forge;
#[cfg(test)]
#[path = "forge/tests.rs"]
mod forge_tests;
mod gh;
#[cfg(test)]
#[path = "gh/tests.rs"]
mod gh_tests;
mod init;
#[cfg(test)]
#[path = "init/tests.rs"]
mod init_tests;
mod input;
#[cfg(test)]
#[path = "input/tests.rs"]
mod input_tests;
mod output;
#[cfg(test)]
#[path = "output/tests.rs"]
mod output_tests;
mod review;
mod secrets;
#[cfg(test)]
#[path = "secrets/tests.rs"]
mod secrets_tests;
mod status;
#[cfg(test)]
#[path = "status/tests.rs"]
mod status_tests;

use std::ffi::OsString;
use std::process::ExitCode;

use cli::{
    Cli, Command, InitArgs, ReplyArgs, RoleCommand, StatusArgs, SubmitReviewArgs, ThreadsArgs,
};
use config::{Config, DetectedRepo, Repo, detect_repo};
use forge::{Access, Forge, ReviewThreads, Token};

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
    match command {
        Command::Init(args) => init(args),
        Command::Status(args) => status(args),
        Command::As(args) => match &args.command {
            RoleCommand::SubmitReview(submit_args) => submit_review(&args.role, submit_args),
            RoleCommand::Threads(threads_args) => threads(&args.role, threads_args),
            RoleCommand::Reply(reply_args) => reply(&args.role, reply_args),
            RoleCommand::CoAuthor => co_author(&args.role).map(|()| ExitCode::SUCCESS),
            RoleCommand::Gh(gh_args) => gh(&args.role, &gh_args.args),
        },
    }
}

/// Creates the role's GitHub App in the browser and records the role (D2, D5, D6).
fn init(args: &InitArgs) -> Result<ExitCode, String> {
    let path = config::default_path()?;
    let environment = init::Environment {
        config_path: &path,
        keys: &secrets::KeyringStore,
        registry: &forge::app_registry(),
        browser: &init::SystemBrowser,
        callback: &init::LoopbackFactory,
        wait: init::CONFIRMATION_TIMEOUT,
    };
    // Notices go to standard error, so standard output is only the result.
    let role = init::init_role(&args.role, &environment, &mut std::io::stderr())?;
    println!("{}", output::init_text(&args.role, &role, &path).trim_end());
    Ok(ExitCode::SUCCESS)
}

fn co_author(role: &str) -> Result<(), String> {
    let path = config::default_path()?;
    let role = Config::load(&path)?
        .role(role)
        .map_err(|error| format!("{error} in {}", path.display()))?;
    println!("{}", role.co_author_trailer());
    Ok(())
}

/// Lists the unresolved review threads of a pull request.
fn threads(role_name: &str, args: &ThreadsArgs) -> Result<ExitCode, String> {
    let (forge, token, repo) = act_as_installed_role(role_name, args.repo.as_deref())?;
    let found = forge.unresolved_threads(&token, &repo, args.pr)?;
    let text = if args.json {
        output::threads_json(&found)?
    } else {
        output::threads_text(&found)
    };
    println!("{}", text.trim_end());
    Ok(ExitCode::SUCCESS)
}

/// Replies to a review thread with the body from standard input, leaving it open (D8).
fn reply(role_name: &str, args: &ReplyArgs) -> Result<ExitCode, String> {
    // Read first, so a bad body fails before any key is read or request is sent.
    let body = input::read_body(std::io::stdin().lock())?;
    let (forge, token, _) = act_as_installed_role(role_name, args.repo.as_deref())?;
    let posted = forge.reply(&token, &args.thread_id, &body)?;
    let text = if args.json {
        output::reply_json(&args.thread_id, &posted)?
    } else {
        output::reply_text(&args.thread_id, &posted)
    };
    println!("{}", text.trim_end());
    Ok(ExitCode::SUCCESS)
}

/// Posts a review from standard input, then resolves the threads it lists (D8-D11). In a
/// repository without the app it runs as the caller's own `gh` login, after a notice.
fn submit_review(role_name: &str, args: &SubmitReviewArgs) -> Result<ExitCode, String> {
    // Read first, so a bad review fails before any key is read or request is sent.
    let text = input::read_body(std::io::stdin().lock())?;
    let input = review::parse_input(&text)?;
    let path = config::default_path()?;
    let role = Config::load(&path)?
        .role(role_name)
        .map_err(|error| format!("{error} in {}", path.display()))?;
    let repo = detect_repo(args.repo.as_deref()).and_then(DetectedRepo::for_github)?;
    let request = review::Request {
        pr: args.pr,
        head: args.head.clone(),
        event: args.event,
        unresolved: if args.allow_unresolved {
            review::UnresolvedPolicy::Allow
        } else {
            review::UnresolvedPolicy::Block
        },
        mode: if args.dry_run {
            review::Mode::DryRun
        } else {
            review::Mode::Post
        },
        input,
    };
    // Only a confirmed missing installation falls back; every error stops here (D11).
    let submission = match forge::connect(role_name, &role)?.access(&repo)? {
        Access::Installed(token, resolver) => {
            let api = forge::installed_reviews(token, resolver, repo, &role);
            review::submit_review(&api, request)?
        }
        Access::NotInstalled => {
            eprintln!("rolane: {}", gh::fallback_notice(role_name, &repo));
            let api = forge::gh_login_reviews(repo)?;
            review::submit_review(&api, request)?
        }
    };
    // Notices go to standard error as well, so a caller who reads only `--json` output
    // from a pipe still sees that the verdict was changed.
    for notice in &submission.plan().notices {
        eprintln!("rolane: notice: {notice}");
    }
    let text = if args.json {
        output::submission_json(&submission)?
    } else {
        output::submission_text(&submission)
    };
    println!("{}", text.trim_end());
    Ok(ExitCode::SUCCESS)
}

/// The forge, the role's token and the repository, for a command that calls the API.
/// Unlike `gh`, these have no fallback to the caller's own credentials (D11).
fn act_as_installed_role(
    role_name: &str,
    repo_flag: Option<&str>,
) -> Result<(impl ReviewThreads + use<>, Token, Repo), String> {
    let path = config::default_path()?;
    let role = Config::load(&path)?
        .role(role_name)
        .map_err(|error| format!("{error} in {}", path.display()))?;
    let repo = detect_repo(repo_flag).and_then(DetectedRepo::for_github)?;
    let forge = forge::connect(role_name, &role)?;
    match forge.access(&repo)? {
        Access::Installed(token, _) => Ok((forge, token, repo)),
        Access::NotInstalled => Err(format!(
            "the app for role `{role_name}` is not installed on {}/{}; \
             this command never falls back to other credentials",
            repo.owner, repo.name
        )),
    }
}

/// Runs `gh` as the role, on the repository `origin` points at (D7, D11).
fn gh(role_name: &str, args: &[OsString]) -> Result<ExitCode, String> {
    gh::check_args(args)?;
    let path = config::default_path()?;
    let role = Config::load(&path)?
        .role(role_name)
        .map_err(|error| format!("{error} in {}", path.display()))?;
    let repo = detect_repo(None).and_then(DetectedRepo::for_github)?;
    gh::check_against_repo(&repo, args)?;
    // Only a confirmed missing installation falls back; every error stops here (D11).
    let access = forge::connect(role_name, &role)?.access(&repo)?;
    if matches!(access, Access::NotInstalled) {
        eprintln!("rolane: {}", gh::fallback_notice(role_name, &repo));
    }
    gh::run(gh::command(&access, &repo, args))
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
