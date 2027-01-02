//! `rolane` library: scoped SDLC role identities (GitHub Apps) for coding agents.

pub mod antigravity;
pub mod claude;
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
pub mod timestamp;
pub mod watch;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use antigravity::agentapi::Agentapi;
use antigravity::app_process::AppProcess;
use antigravity::install::Launch;
use antigravity::queue::Queue;
use antigravity::sidecar::Sidecar;
use cli::{
    Command, Harness, InitArgs, ReplyArgs, RoleCommand, ServiceCommand, SessionArgs,
    SidecarCommand, StatusArgs, SubmitReviewArgs, ThreadsArgs, WatchArgs,
};
use config::{Config, DetectedRepo, Repo, Role, detect_repo, start_error};
use forge::{Access, Forge, ReviewThreads, Token};
use implement::Implementer;
use issue::{Assignment, IssueReference};
use watch::inbox::GithubInbox;
use watch::install;
use watch::journal::Journal;
use watch::launchctl::{self, Launchctl};
use watch::log::{self, BoundedLog};
use watch::login_service::{self, Launchd};
use watch::pace::Pace;
use watch::record::{self, Recorder};
use watch::sessions::{LocalSessions, SystemPrograms};
use watch::watcher::{Mode, Report, Watcher, Watching};

pub fn run(command: &Command) -> Result<ExitCode, String> {
    match command {
        Command::Init(args) => init(args),
        Command::Status(args) => status(args),
        Command::Plan(args) => plan(args),
        Command::Implement(args) => implement(args),
        Command::Watch(args) => watch(args),
        Command::Sidecar(SidecarCommand::Install) => install_sidecar(),
        Command::Sidecar(SidecarCommand::Uninstall) => uninstall_sidecar(),
        Command::Sidecar(SidecarCommand::Run { search_path }) => run_sidecar(search_path),
        Command::As(args) => match &args.command {
            RoleCommand::SubmitReview(submit_args) => submit_review(&args.role, submit_args),
            RoleCommand::Threads(threads_args) => threads(&args.role, threads_args),
            RoleCommand::Reply(reply_args) => reply(&args.role, reply_args),
            RoleCommand::CoAuthor => co_author(&args.role).map(|()| ExitCode::SUCCESS),
            RoleCommand::Gh(gh_args) => gh(&args.role, &gh_args.args),
        },
    }
}

/// How often the sidecar looks at the queue.
const QUEUE_LOOK: Duration = Duration::from_secs(2);
/// How long `agentapi` may take to create a conversation.
const AGENTAPI_LIMIT: Duration = Duration::from_secs(60);
/// The app sets this for a sidecar's process.
const SIDECAR_DATA_VAR: &str = "ANTIGRAVITY_EXECUTABLE_DATA_DIR";

/// Creates a conversation for each queued job, until the app stops the sidecar or ends.
fn run_sidecar(installed_path: &str) -> Result<ExitCode, String> {
    // Run by hand there is no `agentapi`, and every waiting job would be set aside.
    if std::env::var_os(SIDECAR_DATA_VAR).is_none() {
        return Err("`sidecar run` is started by the Antigravity app, as a sidecar".to_owned());
    }
    // Noted first, so that an app that ends while this starts is noticed too.
    let app_process = AppProcess::starter();
    let home = config::home()?;
    let own_path = std::env::var_os("PATH").unwrap_or_default();
    let path = antigravity::search_path(&own_path, installed_path)?;
    let origin_of = move |folder: &Path| config::origin_of_searching(folder, &path);
    let app = Agentapi::new("agentapi", AGENTAPI_LIMIT);
    let mut sidecar = Sidecar::new(home.clone(), origin_of, app);
    let queue = Queue::new(&home);
    queue.prepare()?;
    // One run takes the jobs; another, left from before, waits for it to end.
    let _lock = loop {
        app_process.still_running()?;
        if let Some(lock) = session_log::claim(&queue.lock_path())? {
            break lock;
        }
        std::thread::sleep(QUEUE_LOOK);
    };
    // The app keeps what is printed here as the sidecar's log.
    let mut report = |line: &str| println!("{} {line}", timestamp::utc(SystemTime::now()));
    report(&format!("taking jobs from {}", queue.folder().display()));
    sidecar.recover(&mut report)?;
    let mut held = None;
    loop {
        app_process.still_running()?;
        let now = sidecar.look(&mut report).err();
        // Said when it changes, not at every look.
        if now != held {
            if let Some(why) = &now {
                report(&format!("jobs wait: {why}"));
            }
            held = now;
        }
        std::thread::sleep(QUEUE_LOOK);
    }
}

/// The role `watch` reads and answers comments as.
const WATCH_ROLE: &str = "implementer";

/// Starts the sessions the maintainer's issue comments ask for, until stopped or until
/// an error that waiting cannot mend (D19).
fn watch(args: &WatchArgs) -> Result<ExitCode, String> {
    match args.service {
        Some(ServiceCommand::Install) => return install_service(),
        Some(ServiceCommand::Uninstall) => return uninstall_service(),
        None => {}
    }
    let home = config::home()?;
    let mut journal = if args.as_service {
        let path = log::path(&home);
        Journal::logging(BoundedLog::open(&path, log::SIZE_LIMIT, SystemTime::now)?)
    } else {
        Journal::terminal()
    };
    let watched = if args.dry_run {
        watch_comments(home, Mode::DryRun, &mut journal)
    } else {
        watch_alone(home, &mut journal)
    };
    watched.inspect_err(|error| journal.ended(error))
}

/// Watches as the only watcher on this computer, recording what `status` shows.
fn watch_alone(home: PathBuf, journal: &mut Journal) -> Result<ExitCode, String> {
    let folder = record::folder(&home);
    // Held while watching: two watchers would both start the same session.
    let _lock = session_log::claim(&record::lock_path(&folder))?
        .ok_or("`rolane watch` already runs on this computer")?;
    journal.keep_in(Recorder::starting(&folder, SystemTime::now)?);
    watch_comments(home, Mode::Act, journal)
}

/// What the config must name before anything can be watched.
struct WatchSetup {
    maintainer: String,
    role: Role,
    roots: Vec<PathBuf>,
}

fn watch_setup(home: &Path) -> Result<WatchSetup, String> {
    let path = config::default_path()?;
    let config = Config::load(&path)?;
    let in_config = |error| format!("{error} in {}", path.display());
    let maintainer = config.maintainer().map_err(in_config)?.to_owned();
    let role = config.role(WATCH_ROLE).map_err(in_config)?;
    let roots = config.code_roots(home)?;
    if roots.is_empty() {
        return Err(in_config(
            "no `code_roots` are configured, and watch looks at the clones in them".to_owned(),
        ));
    }
    Ok(WatchSetup {
        maintainer,
        role,
        roots,
    })
}

/// The watch itself, which ends only with an error.
fn watch_comments(home: PathBuf, mode: Mode, journal: &mut Journal) -> Result<ExitCode, String> {
    let WatchSetup {
        maintainer,
        role,
        roots,
    } = watch_setup(&home)?;
    let folder = record::folder(&home);
    let http = forge::http::UreqHttp::new();
    let keys = &secrets::KeyringStore;
    let inbox = GithubInbox::new(WATCH_ROLE, &role, keys, http, SystemTime::now)?;
    let programs = match journal.program_output()? {
        Some(output) => SystemPrograms::writing_to(output),
        None => SystemPrograms::default(),
    };
    let sessions = LocalSessions::new(home, roots.clone(), programs);
    let watching = Watching {
        maintainer: maintainer.clone(),
        record: folder.join("seen.json"),
        mode,
    };
    let mut watcher = Watcher::new(inbox, sessions, watching)?;
    journal.watching()?;
    journal.report(Report::Progress(&format!(
        "watching for comments by {maintainer}; stop with Ctrl-C"
    )));
    let mut pace = Pace::default();
    let mut troubles = Vec::new();
    loop {
        journal.trim();
        let (repos, found) = clones::repositories(&roots, config::origin_of);
        // Said when it changes, not at every look.
        if found != troubles {
            found.iter().for_each(|trouble| journal.trouble(trouble));
            troubles = found;
        }
        let pause = watcher.look(&repos, &mut |report| journal.report(report))?;
        std::thread::sleep(pace.wait_after(pause));
    }
}

/// launchd for the person running rolane, which only macOS has.
fn user_launchd() -> Result<impl Launchd + use<>, String> {
    if !cfg!(target_os = "macos") {
        return Err(
            "the login service is for macOS; elsewhere run `rolane watch` under the system's \
             service manager"
                .to_owned(),
        );
    }
    Ok(Launchctl::new(launchctl::user_id()?, launchctl::run))
}

/// Has macOS run `watch` at login from now on, starting now (D20).
fn install_service() -> Result<ExitCode, String> {
    let mut launchd = user_launchd()?;
    let home = config::home()?;
    // A service that could not start is not installed.
    watch_setup(&home)?;
    let program = installed_program()?;
    let search_path = installed_search_path()?;
    install::install(&home, &program, &search_path, &mut launchd)?;
    let agent = login_service::plist_path(&home);
    let text = output::install_text(&agent, &program, &log::path(&home));
    println!("{}", text.trim_end());
    Ok(ExitCode::SUCCESS)
}

/// Where this rolane is, by a path that an upgrade keeps.
fn installed_program() -> Result<PathBuf, String> {
    let program = std::env::current_exe()
        .and_then(std::path::absolute)
        .map_err(|error| format!("cannot tell where rolane is: {error}"))?;
    let program = login_service::stable_program(&program);
    if !program.is_file() {
        return Err(format!("there is no program at {}", program.display()));
    }
    Ok(program)
}

/// The `PATH` that a program rolane installs gets from this shell.
fn installed_search_path() -> Result<String, String> {
    // An unset `PATH` holds no folder, which is refused.
    login_service::search_path(&std::env::var_os("PATH").unwrap_or_default())
}

/// Declares the Antigravity sidecar, which the maintainer then turns on in the app.
fn install_sidecar() -> Result<ExitCode, String> {
    let home = config::home()?;
    let roots = Config::load(&config::path_in(&home))?.code_roots(&home)?;
    let clones = clones::github_folders(&roots, config::origin_of)?;
    let grants = antigravity::install::grants(&clones)?;
    let program = installed_program()?;
    let program_text = program
        .to_str()
        .ok_or_else(|| format!("{} is not UTF-8", program.display()))?;
    let search_path = installed_search_path()?;
    let launch = Launch {
        program: program_text,
        search_path: &search_path,
    };
    let file = antigravity::install::install(&home, launch, &grants)?;
    println!(
        "{}",
        output::sidecar_install_text(&file, &grants).trim_end()
    );
    Ok(ExitCode::SUCCESS)
}

fn uninstall_sidecar() -> Result<ExitCode, String> {
    let home = config::home()?;
    let removed = antigravity::install::uninstall(&home)?;
    let queue = Queue::new(&home);
    let waiting = queue.waiting()?.len();
    println!(
        "{}",
        output::sidecar_removal_text(removed, waiting, queue.folder()).trim_end()
    );
    Ok(ExitCode::SUCCESS)
}

fn uninstall_service() -> Result<ExitCode, String> {
    let mut launchd = user_launchd()?;
    let removal = install::uninstall(&config::home()?, &mut launchd)?;
    println!("{}", output::removal_text(&removal).trim_end());
    Ok(ExitCode::SUCCESS)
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
    let forge = forge::connect(role_name, &role)?;
    let submission = match forge.access(&repo)? {
        Access::Installed(token, resolver) => {
            let slug = forge.app_slug()?;
            let api = forge::installed_reviews(token, resolver, repo, &slug);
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
    let command = match args.with {
        Harness::Claude => {
            claude::check_login()?;
            plan::claude_command(&issue, &folder)
        }
        Harness::Codex => plan::codex_command(&issue, &folder),
        Harness::Agy => return plan_in_antigravity(&issue),
    };
    run_harness(command)
}

/// Queues the plan for the sidecar, which creates the conversation (D21).
fn plan_in_antigravity(issue: &Assignment) -> Result<ExitCode, String> {
    let home = config::home()?;
    let roots = Config::load(&config::path_in(&home))?.code_roots(&home)?;
    // The sidecar may read the clones in `code_roots`, not a worktree this may run in.
    let clone = clones::find_clone(issue.repo, &roots, config::origin_of)?;
    let waits = antigravity::handover::queue_plan(&home, issue, &clone)?;
    let text = output::queued_text(issue, waits.as_deref());
    println!("{}", text.trim_end());
    Ok(ExitCode::SUCCESS)
}

/// Hands an issue to a harness to implement, unless a session already does (D18).
fn implement(args: &SessionArgs) -> Result<ExitCode, String> {
    let implementer = Implementer::try_from(args.with)?;
    let (repo, number, folder) = locate_issue(&args.issue)?;
    let assignment = Assignment {
        repo: &repo,
        number,
        notes: None,
    };
    if matches!(args.with, Harness::Claude) {
        claude::check_login()?;
    }
    let issue = format!("{}/{}#{number}", repo.owner, repo.name);
    let home = config::home()?;
    let path = session_log::log_path(&home, &repo, number);
    // Held until the session is started.
    let log = implement::claim_issue(&home, &repo, number, implement::claude_agents).map_err(
        |refusal| match refusal {
            implement::Refusal::Busy(why) | implement::Refusal::Failed(why) => why,
        },
    )?;
    match implementer {
        Implementer::Claude => run_harness(implement::claude_command(&assignment, &folder)),
        Implementer::Codex => {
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
    let watcher = status::check_watcher(&record::folder(&config::home()?));
    let report = status::check_roles(&config, repo, watcher, forge::connect)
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
