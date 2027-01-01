//! `rolane` library: scoped SDLC role identities (GitHub Apps) for coding agents.

pub mod cli;
pub mod clones;
pub mod config;
pub mod diff;
pub mod forge;
pub mod gh;
pub mod implement;
pub mod init;
pub mod input;
pub mod issue;
pub mod output;
pub mod plan;
pub mod review;
pub mod secrets;
pub mod session_log;
pub mod status;
pub mod watch;

use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::ExitCode;

use cli::{
    Command, Harness, InitArgs, ReplyArgs, RoleCommand, SessionArgs, StatusArgs, SubmitReviewArgs,
    ThreadsArgs,
};
use config::{Config, DetectedRepo, Repo, detect_repo};
use forge::{Access, Forge, ReviewThreads, Token};
use issue::{Assignment, IssueReference};

pub fn run(command: &Command) -> Result<ExitCode, String> {
    match command {
        Command::Init(args) => init(args),
        Command::Status(args) => status(args),
        Command::Plan(args) => plan(args),
        Command::Implement(args) => implement(args),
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
        org: args.org.as_deref(),
        name: args.name.as_deref(),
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

/// Replies to a review thread leaving it open (D8).
fn reply(role_name: &str, args: &ReplyArgs) -> Result<ExitCode, String> {
    // Read first, so a bad body fails before any key is read or request is sent.
    let body = input::read_source(&args.source, std::io::stdin().lock())?;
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

/// Posts a review, then resolves the threads it lists (D8-D11). In a
/// repository without the app it runs as the caller's own `gh` login, after a notice.
fn submit_review(role_name: &str, args: &SubmitReviewArgs) -> Result<ExitCode, String> {
    // Read first, so a bad review fails before any key is read or request is sent.
    let text = input::read_source(&args.source, std::io::stdin().lock())?;
    let input = review::parse_input(&text)?;
    let path = config::default_path()?;
    let role = Config::load(&path)?
        .role(role_name)
        .map_err(|error| format!("{error} in {}", path.display()))?;
    let repo = detect_repo(args.repo.as_deref())?;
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
    let repo = detect_repo(repo_flag)?;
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
    let repo = detect_repo(None)?;
    gh::check_against_repo(&repo, args)?;
    // Only a confirmed missing installation falls back; every error stops here (D11).
    let access = forge::connect(role_name, &role)?.access(&repo)?;
    if matches!(access, Access::NotInstalled) {
        eprintln!("rolane: {}", gh::fallback_notice(role_name, &repo));
    }
    gh::run(gh::command(&access, &repo, args))
}

/// The clone of the current directory and the GitHub repository it belongs to.
fn current_repo() -> Result<(Repo, PathBuf), String> {
    let folder = config::current_clone()?;
    let repo = config::origin_of(&folder).and_then(DetectedRepo::for_github)?;
    Ok((repo, folder))
}

/// The issue's repository, its number and the clone to work from.
fn locate_issue(issue: &str) -> Result<(Repo, u64, PathBuf), String> {
    match IssueReference::parse(issue)? {
        IssueReference::Url(repo, number) => {
            let roots = Config::load(&config::default_path()?)?.code_roots(&config::home()?)?;
            let folder = clones::find_clone(&repo, &roots, config::origin_of)?;
            Ok((repo, number, folder))
        }
        IssueReference::Number(number) => {
            let (repo, folder) = current_repo().map_err(|error| {
                format!(
                    "{error}; run this in a clone of the issue's repository or pass the issue URL"
                )
            })?;
            Ok((repo, number, folder))
        }
    }
}

/// Hands an issue to a harness to plan, in the clone of its repository (D18).
fn plan(args: &SessionArgs) -> Result<ExitCode, String> {
    let (repo, number, folder) = locate_issue(&args.issue)?;
    let issue = Assignment {
        repo: &repo,
        number,
        notes: None,
    };
    run_harness(match args.with {
        Harness::Claude => plan::claude_command(&issue, &folder),
        Harness::Codex => plan::codex_command(&issue, &folder),
    })
}

/// Hands an issue to a harness to implement, unless a session already does (D18).
fn implement(args: &SessionArgs) -> Result<ExitCode, String> {
    let (repo, number, folder) = locate_issue(&args.issue)?;
    let assignment = Assignment {
        repo: &repo,
        number,
        notes: None,
    };
    let issue = format!("{}/{}#{number}", repo.owner, repo.name);
    let path = session_log::log_path(&config::home()?, &repo, number);
    // Held until the session is started, so two commands at once cannot both pass.
    let log = session_log::claim(&path)?.ok_or_else(|| {
        format!(
            "a session already works on {issue}; its output is in {}",
            path.display()
        )
    })?;
    if let Some(id) = unfinished_claude_session(&repo, number)? {
        return Err(format!(
            "a Claude Code session already works on {issue} or waits for you; open it with \
             `claude attach {id}`"
        ));
    }
    match args.with {
        Harness::Claude => run_harness(implement::claude_command(&assignment, &folder)),
        Harness::Codex => {
            let mut command = implement::codex_command(&assignment, &folder, log)?;
            command
                .spawn()
                .map_err(|error| start_error(&command, &error))?;
            println!(
                "Codex works on {issue}. Its output starts with the session id and is added to\n{}\n\
                 When it has finished, continue in the Codex app or with `codex resume <id>`.",
                path.display()
            );
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Asks Claude Code, if it is installed.
fn unfinished_claude_session(repo: &Repo, number: u64) -> Result<Option<String>, String> {
    let mut command = std::process::Command::new("claude");
    let output = match command.args(["agents", "--json"]).output() {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        output => output.map_err(|error| start_error(&command, &error))?,
    };
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(format!("`claude agents --json` failed: {}", reason.trim()));
    }
    let agents = String::from_utf8_lossy(&output.stdout);
    implement::unfinished_claude_session(&agents, repo, number)
}

fn run_harness(mut command: std::process::Command) -> Result<ExitCode, String> {
    let status = command
        .status()
        .map_err(|error| start_error(&command, &error))?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn start_error(command: &std::process::Command, error: &std::io::Error) -> String {
    let program = command.get_program().display();
    let folder = command.get_current_dir();
    let place = folder.map_or(String::new(), |folder| format!(" in {}", folder.display()));
    format!("cannot start `{program}`{place}: {error}")
}

/// Prints the report, and fails when any role has an error (D11).
fn status(args: &StatusArgs) -> Result<ExitCode, String> {
    let path = config::default_path()?;
    let config = Config::load(&path)?;
    let detected = detect_repo(args.repo.as_deref());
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
