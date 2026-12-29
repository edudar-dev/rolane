//! `rolane` library: scoped SDLC role identities (GitHub Apps) for coding agents.

pub mod cli;
pub mod clones;
pub mod config;
pub mod diff;
pub mod forge;
pub mod gh;
pub mod init;
pub mod input;
pub mod issue;
pub mod output;
pub mod plan;
pub mod review;
pub mod secrets;
pub mod status;

use std::ffi::OsString;
use std::process::ExitCode;

use cli::{
    Command, Harness, InitArgs, PlanArgs, ReplyArgs, RoleCommand, StatusArgs, SubmitReviewArgs,
    ThreadsArgs,
};
use config::{Config, DetectedRepo, Repo, detect_repo};
use forge::{Access, Forge, ReviewThreads, Token};
use init::browser::launch::{opener, start_detached};
use issue::IssueReference;

pub fn run(command: &Command) -> Result<ExitCode, String> {
    match command {
        Command::Init(args) => init(args),
        Command::Status(args) => status(args),
        Command::Plan(args) => plan(args),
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

const NO_CURRENT_REPO: &str = "the current directory has no `origin` on github.com that rolane \
    can read; run this in a clone of the issue's repository or pass the issue URL";

/// Plans the work on an issue in a session that can only read, and opens it (D18).
fn plan(args: &PlanArgs) -> Result<ExitCode, String> {
    let (repo, number, folder) = match IssueReference::parse(&args.issue)? {
        IssueReference::Url(repo, number) => {
            let roots = Config::load(&config::default_path()?)?.code_roots(&config::home()?)?;
            let folder = clones::find_clone(&repo, &roots, config::origin_of)?;
            (repo, number, folder)
        }
        IssueReference::Number(number) => {
            // The reason from `detect_repo` advises `--repo`, which `plan` does not have.
            let repo = detect_repo(None)
                .and_then(DetectedRepo::for_github)
                .map_err(|_| NO_CURRENT_REPO)?;
            (repo, number, config::current_clone()?)
        }
    };
    let gh = gh::GhProcess { repo: repo.clone() };
    let issue = issue::read_issue(&gh, repo, number)?;
    let session = plan::prompt::planning_session(&issue, folder);
    if args.dry_run {
        println!("{}", output::planning_dry_run_text(&session).trim_end());
        return Ok(ExitCode::SUCCESS);
    }
    eprintln!("rolane: planning {}; this can take minutes", session.name);
    let link = match args.with {
        Harness::Claude => plan::claude::plan(&session)?,
        Harness::Codex => plan::codex::plan(&session)?,
    };
    println!("{}", output::planned_text(&session, &link).trim_end());
    // The session is saved by now, so a failure to open it does not lose the plan.
    if let Err(error) = start_detached(opener(&link)) {
        eprintln!("rolane: notice: {error}; open the link yourself");
    }
    Ok(ExitCode::SUCCESS)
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
