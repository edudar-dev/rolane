use asserting::prelude::*;
use std::env::consts::EXE_SUFFIX;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rolane"))
        .args(args)
        .output()
        .expect("runs rolane")
}

/// The exit code of a command that fails with an error message.
const FAILURE: i32 = 1;

const REVIEWER_CONFIG: &str = "[roles.reviewer]\nprovider = \"github\"\napp_id = 1\n\
                               slug = \"myname-reviewer\"\nbot_user_id = 2\n";
const REVIEWER_TRAILER: &str =
    "Co-authored-by: myname-reviewer[bot] <2+myname-reviewer[bot]@users.noreply.github.com>";

/// A temporary home folder, removed on drop, so no test reads the real config.
struct TestHome(PathBuf);

impl TestHome {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("rolane-cli-test-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&path).expect("creates the test home");
        Self(path)
    }

    fn with_config(text: &str) -> Self {
        let home = Self::new();
        let path = home.config_file();
        std::fs::create_dir_all(path.parent().expect("has a folder")).expect("creates the folder");
        std::fs::write(&path, text).expect("writes the config");
        home
    }

    fn config_file(&self) -> PathBuf {
        self.0.join(".config").join("rolane").join("config.toml")
    }

    /// The config path as error messages show it.
    fn config_path(&self) -> String {
        self.config_file().display().to_string()
    }

    /// The command, run in the home folder, which is outside any clone.
    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rolane"));
        command
            .args(args)
            .current_dir(&self.0)
            .env("HOME", &self.0)
            .env("USERPROFILE", &self.0);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("runs rolane")
    }

    fn run_with_stdin(&self, args: &[&str], input: &str) -> Output {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("starts rolane");
        let mut stdin = child.stdin.take().expect("has standard input");
        stdin
            .write_all(input.as_bytes())
            .expect("writes standard input");
        drop(stdin);
        child.wait_with_output().expect("runs rolane")
    }
}

impl Drop for TestHome {
    fn drop(&mut self) {
        // Nothing to report from a destructor; a leftover folder only wastes space.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn init_rejects_an_organization_that_can_escape_the_settings_path() {
    let output = run(&["init", "reviewer", "--org", "../other", "--name", "Review"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("organization login"));
}

#[test]
fn help_flag_displays_help() {
    let output = run(&["--help"]);
    assert!(!stdout(&output).contains("\n  help "));
    assert_that!(output.status.success()).is_true();
    assert_that!(stdout(&output)).contains(format!("Usage: rolane{EXE_SUFFIX} <COMMAND>"));
    assert_that!(stderr(&output)).is_empty();
}

#[test]
fn role_help_displays_help() {
    let output = run(&["as", "reviewer", "--help"]);
    let help = stdout(&output);
    assert!(!help.contains("\n  help "));
    assert!(!help.contains("stdin"));
    assert!(help.contains("Submit a pull request review"));
    assert!(help.contains("Reply inline to a review thread"));
    assert_that!(output.status.success()).is_true();
    assert_that!(stdout(&output))
        .contains(format!("Usage: rolane{EXE_SUFFIX} as <ROLE> <COMMAND>"));
    assert_that!(stderr(&output)).is_empty();
}

#[test]
fn review_help_describes_json_and_input_flags() {
    let output = run(&["as", "reviewer", "submit-review", "--help"]);
    assert!(output.status.success());
    let help = stdout(&output);
    for field in [
        "body",
        "comments",
        "path",
        "line",
        "start_line",
        "side",
        "resolve_thread_ids",
    ] {
        assert!(help.contains(&format!("\"{field}\"")), "missing {field}");
    }
    assert!(help.contains("--body "));
    assert!(help.contains("--body-file"));
}

#[test]
fn short_help_works_at_each_level() {
    for args in [
        &["-h"][..],
        &["as", "reviewer", "-h"],
        &["as", "reviewer", "submit-review", "-h"],
        &["as", "reviewer", "reply", "-h"],
    ] {
        let output = run(args);
        assert!(output.status.success());
        assert!(stdout(&output).contains("Usage:"));
    }
}

#[test]
fn version_flag_displays_package_version() {
    let output = run(&["--version"]);
    assert_that!(output.status.success()).is_true();
    assert_that!(stdout(&output)).contains(env!("CARGO_PKG_VERSION"));
    assert_that!(stderr(&output)).is_empty();
}

#[test]
fn no_arguments_shows_help_instead_of_running() {
    let output = run(&[]);
    assert_that!(output.status.success()).is_false();
    assert_that!(stdout(&output)).is_empty();
    assert_that!(stderr(&output)).contains(format!("Usage: rolane{EXE_SUFFIX} <COMMAND>"));
}

#[test]
fn role_commands_outside_a_clone_advise_the_repo_flag() {
    let home = TestHome::with_config(REVIEWER_CONFIG);
    let output = home.run(&["as", "reviewer", "threads", "7"]);
    assert_that!(stderr(&output)).contains("pass --repo owner/repo");
}

#[test]
fn co_author_prints_the_role_trailer() {
    let home = TestHome::with_config(REVIEWER_CONFIG);
    let output = home.run(&["as", "reviewer", "co-author"]);
    assert_that!(output.status.success()).is_true();
    assert_that!(stdout(&output).trim_end()).is_equal_to(REVIEWER_TRAILER);
    assert_that!(stderr(&output)).is_empty();
}

#[test]
fn a_missing_config_fails_naming_its_path() {
    let home = TestHome::new();
    let output = home.run(&["as", "reviewer", "co-author"]);
    assert_that!(output.status.code()).is_equal_to(Some(FAILURE));
    assert_that!(stdout(&output)).is_empty();
    assert_that!(stderr(&output)).contains(format!("no config file at {}", home.config_path()));
}

#[test]
fn an_unknown_role_fails_naming_the_config_path() {
    let home = TestHome::with_config(REVIEWER_CONFIG);
    let output = home.run(&["as", "writer", "co-author"]);
    assert_that!(output.status.code()).is_equal_to(Some(FAILURE));
    assert_that!(stdout(&output)).is_empty();
    assert_that!(stderr(&output)).contains(format!(
        "unknown role `writer` (configured: reviewer) in {}",
        home.config_path()
    ));
}

#[test]
fn submit_review_rejects_a_bad_review_before_reading_the_config() {
    let home = TestHome::new();
    let output = home.run_with_stdin(
        &[
            "as",
            "reviewer",
            "submit-review",
            "7",
            "--head",
            "abc",
            "--event",
            "COMMENT",
        ],
        "not json",
    );
    assert_that!(output.status.code()).is_equal_to(Some(FAILURE));
    assert_that!(stdout(&output)).is_empty();
    assert_that!(stderr(&output)).contains("the review is not valid JSON");
    assert_that!(stderr(&output)).does_not_contain("config");
}

#[test]
fn reply_rejects_an_empty_body_before_reading_the_config() {
    let home = TestHome::new();
    let output = home.run_with_stdin(&["as", "reviewer", "reply", "PRRT_1"], " \n");
    assert_that!(output.status.code()).is_equal_to(Some(FAILURE));
    assert_that!(stdout(&output)).is_empty();
    assert_that!(stderr(&output)).contains("the body on standard input is empty");
    assert_that!(stderr(&output)).does_not_contain("config");
}

#[test]
fn gh_refuses_an_unlisted_command_before_reading_the_config() {
    let home = TestHome::new();
    let output = home.run(&["as", "reviewer", "gh", "auth", "token"]);
    assert_that!(output.status.code()).is_equal_to(Some(FAILURE));
    assert_that!(stdout(&output)).is_empty();
    assert_that!(stderr(&output)).contains("rolane runs only these gh commands");
    assert_that!(stderr(&output)).does_not_contain("config");
}

#[test]
fn status_rejects_an_invalid_repo_flag() {
    let home = TestHome::with_config(REVIEWER_CONFIG);
    let output = home.run(&["status", "--repo", "not-a-repo"]);
    assert_that!(output.status.code()).is_equal_to(Some(FAILURE));
    assert_that!(stdout(&output)).is_empty();
    assert_that!(stderr(&output)).contains("--repo must be owner/repo, got `not-a-repo`");
}

#[test]
fn status_without_roles_fails_naming_the_config_path() {
    let home = TestHome::with_config("");
    let output = home.run(&["status"]);
    assert_that!(output.status.code()).is_equal_to(Some(FAILURE));
    assert_that!(stdout(&output)).is_empty();
    assert_that!(stderr(&output)).contains(format!(
        "no roles are configured; add a [roles.<name>] section in {}",
        home.config_path()
    ));
}

#[test]
fn plan_with_a_number_outside_a_clone_says_what_to_do() {
    let output = Command::new(env!("CARGO_BIN_EXE_rolane"))
        .args(["plan", "7", "--with", "claude"])
        .current_dir(std::env::temp_dir())
        .output()
        .expect("runs rolane");
    assert_that!(output.status.success()).is_false();
    assert_that!(stderr(&output)).contains("pass the issue URL");
}

#[test]
fn plan_says_when_git_cannot_run() {
    let output = Command::new(env!("CARGO_BIN_EXE_rolane"))
        .args(["plan", "7", "--with", "claude"])
        .env("PATH", "")
        .output()
        .expect("runs rolane");
    assert_that!(output.status.success()).is_false();
    assert_that!(stderr(&output)).contains("cannot run git");
}

#[cfg(unix)]
#[test]
fn plan_and_implement_refuse_claude_when_not_logged_in() {
    use std::os::unix::fs::PermissionsExt;

    let home = TestHome::new();
    let clone = home.0.join("widget");
    std::fs::create_dir_all(&clone).expect("creates clone");
    for args in [
        &["init", "--quiet"][..],
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/my-org/widget",
        ],
    ] {
        let status = Command::new("git")
            .args(args)
            .current_dir(&clone)
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .status()
            .expect("runs git");
        assert!(status.success());
    }

    let bin = home.0.join("bin");
    std::fs::create_dir_all(&bin).expect("creates bin");
    let marker = home.0.join("started");
    let script = format!(
        "#!/bin/sh\n\
         if [ \"$1\" = \"auth\" ] && [ \"$2\" = \"status\" ] && [ \"$3\" = \"--json\" ]; then\n\
           echo '{{\"loggedIn\": false}}'\n\
           exit 1\n\
         fi\n\
         echo \"$@\" > \"{}\"\n\
         exit 0\n",
        marker.display()
    );
    let claude = bin.join("claude");
    std::fs::write(&claude, script).expect("writes fake claude");
    let mut perms = std::fs::metadata(&claude)
        .expect("stats claude")
        .permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&claude, perms).expect("chmod fake claude");

    let path = std::env::join_paths(std::iter::once(bin.clone()).chain(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    )))
    .expect("joins PATH");

    for command in ["plan", "implement"] {
        let output = home
            .command(&[command, "7", "--with", "claude"])
            .current_dir(&clone)
            .env("PATH", &path)
            .output()
            .expect("runs rolane");
        assert_that!(output.status.code()).is_equal_to(Some(FAILURE));
        assert_that!(stderr(&output)).contains("Claude Code is not logged in");
        assert_that!(stderr(&output)).contains("claude auth login");
        assert!(!marker.exists(), "{command} started claude anyway");
    }
    assert!(
        !home
            .0
            .join(".local/state/rolane/implement/my-org/widget/7.log")
            .exists()
    );
}

#[test]
fn plan_runs_only_known_harnesses() {
    let output = run(&["plan", "7", "--with", "sh"]);
    assert_that!(output.status.success()).is_false();
    assert_that!(stderr(&output)).contains("possible values: claude, codex");
}

#[test]
fn implement_and_fix_take_the_same_arguments() {
    for name in ["implement", "fix"] {
        let output = Command::new(env!("CARGO_BIN_EXE_rolane"))
            .args([name, "7", "--with", "codex"])
            .current_dir(std::env::temp_dir())
            .output()
            .expect("runs rolane");
        assert_that!(output.status.success()).is_false();
        assert_that!(stderr(&output)).contains("pass the issue URL");
    }
}

const IMPLEMENTER_CONFIG: &str = "[roles.implementer]\nprovider = \"github\"\napp_id = 1\n\
                                  slug = \"myname-implementer\"\nbot_user_id = 2\n";

#[test]
fn watch_refuses_to_start_without_what_it_needs() {
    let roots = "code_roots = [\"~/code\"]\n";
    let maintainer = "maintainer = \"octocat\"\n";
    let cases = [
        (format!("{roots}{IMPLEMENTER_CONFIG}"), "maintainer"),
        (
            format!("{roots}{maintainer}{REVIEWER_CONFIG}"),
            "implementer",
        ),
        (format!("{maintainer}{IMPLEMENTER_CONFIG}"), "code_roots"),
    ];
    for (config, missing) in cases {
        let home = TestHome::with_config(&config);
        for args in [&["watch"][..], &["watch", "--dry-run"]] {
            let output = home.run(args);
            assert_that!(output.status.code()).is_equal_to(Some(FAILURE));
            assert_that!(stderr(&output)).contains(missing);
            assert_that!(stderr(&output)).contains(home.config_path());
        }
    }
}

/// A role of another provider is reported without asking the keyring for anything.
const OTHER_PROVIDER_CONFIG: &str = "[roles.planner]\nprovider = \"gitlab\"\n";

#[test]
fn status_says_whether_the_watcher_runs() {
    let home = TestHome::with_config(OTHER_PROVIDER_CONFIG);
    let output = home.run(&["status"]);
    assert_that!(stdout(&output)).contains("watcher: not running\n  last_error: none");
    let lock = home.0.join(".local/state/rolane/watch/watch.lock");
    let _held = rolane::session_log::claim(&lock).expect("can lock");
    let output = home.run(&["status"]);
    assert_that!(stdout(&output)).contains("watcher: starting");
}

#[test]
fn a_watcher_that_cannot_start_says_why_in_status() {
    let home = TestHome::with_config(OTHER_PROVIDER_CONFIG);
    home.run(&["watch"]);
    let shown = stdout(&home.run(&["status"]));
    assert_that!(shown.as_str()).contains("watcher: not running\n  last_error: 2");
    assert_that!(shown.as_str()).contains("maintainer");
}

#[test]
fn a_watcher_run_as_a_service_writes_to_its_log() {
    let home = TestHome::with_config(OTHER_PROVIDER_CONFIG);
    let output = home.run(&["watch", "--as-service"]);
    assert_that!(output.status.code()).is_equal_to(Some(FAILURE));
    let path = home.0.join("Library/Logs/rolane/watch.log");
    let log = std::fs::read_to_string(path).expect("reads the log");
    assert_that!(log.as_str()).contains("maintainer");
    assert_that!(stdout(&home.run(&["status"]))).contains("maintainer");
}

#[test]
fn a_service_that_finds_a_watcher_running_logs_it_and_records_nothing() {
    let home = TestHome::with_config(OTHER_PROVIDER_CONFIG);
    let lock = home.0.join(".local/state/rolane/watch/watch.lock");
    let _held = rolane::session_log::claim(&lock).expect("can lock");
    home.run(&["watch", "--as-service"]);
    let path = home.0.join("Library/Logs/rolane/watch.log");
    let log = std::fs::read_to_string(path).expect("reads the log");
    assert_that!(log.as_str()).contains("already runs");
    assert!(!lock.with_file_name("state.json").exists());
}

/// Never run on macOS, where it would reach the real launchd of whoever runs the tests.
#[cfg(not(target_os = "macos"))]
#[test]
fn the_login_service_is_refused_where_there_is_no_launchd() {
    for command in ["install", "uninstall"] {
        let output = TestHome::new().run(&["watch", command]);
        assert_that!(output.status.code()).is_equal_to(Some(FAILURE));
        assert_that!(stderr(&output)).contains("macOS");
    }
}

#[test]
fn watch_help_leaves_the_service_flag_out() {
    let help = stdout(&run(&["watch", "--help"]));
    assert!(help.contains("--dry-run"), "{help}");
    assert!(!help.contains("--as-service"), "{help}");
}

#[test]
fn a_dry_run_of_the_watcher_records_nothing() {
    let home = TestHome::with_config(REVIEWER_CONFIG);
    home.run(&["watch", "--dry-run"]);
    assert!(!home.0.join(".local").exists());
}

#[test]
fn a_second_watcher_is_refused() {
    let config =
        format!("code_roots = [\"~/code\"]\nmaintainer = \"octocat\"\n{IMPLEMENTER_CONFIG}");
    let home = TestHome::with_config(&config);
    let lock = home.0.join(".local/state/rolane/watch/watch.lock");
    let _held = rolane::session_log::claim(&lock).expect("can lock");
    let output = home.run(&["watch"]);
    assert_that!(output.status.code()).is_equal_to(Some(FAILURE));
    assert_that!(stderr(&output)).contains("already runs");
}

#[test]
fn the_sidecar_runs_only_under_the_app() {
    let home = TestHome::new();
    let output = home
        .command(&["sidecar", "run", "--search-path", "/usr/bin"])
        .env_remove("ANTIGRAVITY_EXECUTABLE_DATA_DIR")
        .output()
        .expect("runs rolane");
    assert_eq!(output.status.code(), Some(FAILURE));
    assert!(
        stderr(&output).contains("Antigravity app"),
        "{}",
        stderr(&output)
    );
    assert!(!home.0.join(".local").exists());
}

/// A home with a clone of `my-org/widget` in its code root.
fn home_with_a_clone() -> TestHome {
    let home = TestHome::with_config("code_roots = [\"~/code\"]\n");
    let clone = home.0.join("code").join("widget");
    std::fs::create_dir_all(&clone).expect("creates the clone");
    let url = "https://github.com/my-org/widget";
    for args in [&["init", "--quiet"][..], &["remote", "add", "origin", url]] {
        let git = Command::new("git").args(args).current_dir(&clone).status();
        assert!(git.expect("runs git").success());
    }
    home
}

#[test]
fn a_plan_with_agy_is_queued_and_says_what_it_waits_for() {
    let home = home_with_a_clone();
    let issue = "https://github.com/my-org/widget/issues/7";
    let output = home.run(&["plan", issue, "--with", "agy"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let said = stdout(&output);
    assert!(
        said.starts_with("Queued a plan of my-org/widget#7"),
        "{said}"
    );
    assert!(said.contains("rolane sidecar install"), "{said}");
    let queue = home.0.join(".local/state/rolane/antigravity/queue");
    assert_eq!(queue.read_dir().expect("has a queue").count(), 1);
}

#[test]
fn implement_with_agy_is_refused_before_anything_is_looked_up() {
    let home = TestHome::new();
    for command in ["implement", "fix"] {
        let output = home.run(&[command, "7", "--with", "agy"]);
        assert_eq!(output.status.code(), Some(FAILURE));
        let error = stderr(&output);
        assert!(error.contains("does not work with agy"), "{error}");
    }
}

#[test]
fn the_sidecar_is_installed_with_a_grant_for_each_clone_and_removed() {
    let home = home_with_a_clone();
    let installed = home.run(&["sidecar", "install"]);
    assert_eq!(installed.status.code(), Some(0), "{}", stderr(&installed));
    let said = stdout(&installed);
    for expected in [
        "read_file(",
        "widget",
        "read_url(github.com)",
        "execute_url(github.com)",
        "command(*)",
    ] {
        assert!(said.contains(expected), "{said}");
    }
    let file = home
        .0
        .join(".gemini/config/sidecars/rolane-plan/sidecar.json");
    assert!(file.is_file());
    let removed = home.run(&["sidecar", "uninstall"]);
    assert_eq!(stdout(&removed).lines().next(), Some("sidecar: removed"));
    assert!(!file.exists());
}

/// A shell stands in for the app: it starts the sidecar and ends when its input does.
#[cfg(unix)]
#[test]
fn a_sidecar_that_outlives_the_app_ends_instead_of_taking_jobs() {
    use std::io::{BufRead, BufReader};
    use std::sync::mpsc::{self, RecvTimeoutError};

    const LIMIT: std::time::Duration = std::time::Duration::from_secs(30);
    let home = TestHome::new();
    let script = "\"$0\" sidecar run --search-path=/usr/bin 2>&1 & echo $!; read line";
    let mut app = Command::new("sh")
        .args(["-c", script, env!("CARGO_BIN_EXE_rolane")])
        .env("HOME", &home.0)
        .env("ANTIGRAVITY_EXECUTABLE_DATA_DIR", &home.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("starts the shell");
    let output = BufReader::new(app.stdout.take().expect("has output"));
    // The channel closes when the shell and the sidecar have both ended.
    let (say, heard) = mpsc::channel();
    std::thread::spawn(move || {
        for line in output.lines().map_while(Result::ok) {
            if say.send(line).is_err() {
                break;
            }
        }
    });
    let (mut sidecar, mut started) = (None, false);
    while sidecar.is_none() || !started {
        let line = heard.recv_timeout(LIMIT).expect("the sidecar starts");
        started |= line.contains("taking jobs");
        sidecar = sidecar.or(line.parse::<u32>().ok());
    }
    drop(app.stdin.take());
    app.wait().expect("the shell ends");
    let mut last = String::new();
    loop {
        match heard.recv_timeout(LIMIT) {
            Ok(line) => last.push_str(&line),
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                let pid = sidecar.expect("known").to_string();
                let killed = Command::new("kill").arg(&pid).status();
                panic!("the sidecar is still running; killed it: {killed:?}");
            }
        }
    }
    assert!(last.contains("has ended"), "{last}");
}
