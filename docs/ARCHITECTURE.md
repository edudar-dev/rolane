# Architecture

How rolane behaves on `main`: contracts, limits and failure behaviour. The choices
behind them are listed in [DECISIONS.md](DECISIONS.md) and cited here by ID.

`rolane` is a Rust CLI that lets agents act as scoped SDLC roles (starting with GitHub
Apps for `reviewer` and `implementer`) instead of sharing a person's credentials.

```mermaid
flowchart LR
    subgraph Local["Local machine"]
        Cfg["~/.config/rolane/config.toml"]
        KR["OS keyring"]
        Bin["rolane"]
    end
    Agents["Harnesses: reviewer, implementer"] -->|"rolane as role cmd"| Bin
    Cfg --> Bin
    KR -.->|"PEM -> in-memory JWT -> installation lookup -> 1h repo token"| Bin
    Bin -->|"REST reviews + GraphQL reviewThreads"| GH["GitHub API"]
```

## Modules

`src/main.rs` is a thin entry point over the library in `src/lib.rs`. Pure logic takes
values and traits; the network, keyring, filesystem and processes sit at the edges.

| Module | Responsibility |
|---|---|
| `cli`, `input`, `output` | Argument shapes and `argv[0]` shim, body sources, text and JSON |
| `config` | Role configuration, `code_roots` and repository detection |
| `clones` | Which local folder is the clone of a repository, and which repositories have one |
| `issue` | How an issue is named, and what is handed to a harness |
| `claude` | Checks that Claude Code is logged in before starting a session |
| `plan` | The harness command that plans an issue |
| `implement` | The harness command that implements an issue, and whether one already runs |
| `session_log` | The log of a detached session, held while it runs |
| `timestamp` | Times as the watcher records them |
| `watch` | Reading an issue comment as a command, the comments GitHub has for it, which of them are handled, what follows, and the login service |
| `init` | App manifest flow: browser, loopback callback, key storage, role entry |
| `secrets` | Private keys in the OS keyring |
| `forge` | GitHub authentication, token minting, HTTPS and rate limits, reviews, threads and issue comments |
| `review` | Review input, guardrails, submission and thread handover |
| `gh` | The pinned `gh` pass-through |
| `status` | What each role can do on a repository, and whether the watcher runs |
| `antigravity` | The job queue, the sidecar that empties it, its installation and what the app records about it |
| `diff` | Which diff lines accept inline comments |

## Command line (D1)

- The tool is `rolane`, a standalone Rust binary installed as `rolane` on `PATH`.
- One binary with role-scoped subcommands: `rolane as <role> <cmd>` and
  `rolane init <role>`, plus `rolane status`, `rolane plan <issue>`,
  `rolane implement <issue>`, `rolane watch`, `rolane watch install|uninstall` and
  `rolane sidecar install|uninstall`.
- Optional `argv[0]` symlinks: `rolane-<role> <cmd>` is `rolane as <role> <cmd>`, and
  `gh-<role> <args...>` is `rolane as <role> gh <args...>`. Directories and a Windows
  `.exe` suffix are ignored; plain `rolane` has no role.
- Role commands: `submit-review`, `threads`, `reply`, `co-author`, `gh`.

## Roles and repository detection (D2)

- Roles are arbitrary names in `~/.config/rolane/config.toml`, each with
  `provider = "github"` in v0.1 plus `app_id`, `slug` and `bot_user_id`.
- `init` ships `reviewer` and `implementer` presets. `planner`, `writer` and `releaser`
  presets wait until the roles have been exercised; any other role name fails.
- `init` refuses a role that is already in the config file or that already has a key in
  the keyring, rather than overwriting either.
- Repository detection reads `origin` on github.com, gitlab.com, bitbucket.org and
  codeberg.org and records the provider; GitHub App commands refuse the others and name
  the provider. Unknown hosts, SSH aliases included, need `--repo`, which has no host
  and means the role's provider.

## Installation routing (D3)

- The installation is found per request with `GET /repos/{owner}/{repo}/installation`
  using an App JWT. No `installation_id` is stored, so it works across personal accounts
  and organizations.
- A `404` from this call is not enough to mean "not installed": GitHub also answers
  `404` (`Integration not found`) to a JWT whose app ID it does not know. On a `404`,
  `GET /app` is called with the same JWT, and only a `200` naming the configured
  `app_id` means "not installed" and triggers the external-repo fallback (D11). Any
  other answer is an error.

## Git and pull request ownership (D4)

- `implementer` owns PRs, comments and thread replies through `rolane`.
- Commits stay human-authored with a `Co-authored-by: <implementer-bot>` trailer
  (printed by `co-author` from the configured `slug` and `bot_user_id`, without
  contacting GitHub). `git push` keeps using the existing SSH key.

## App permissions and tokens (D5)

- `reviewer`: Pull requests R/W, Contents R, Issues R.
- `implementer`: Pull requests R/W, Issues R/W, Contents R, Checks R.
- With these defaults neither bot can push to `main` or merge.
- GitHub lets an app resolve a review thread only with Contents write. The maintainer may
  grant it to an app by hand, and the grant itself is the opt-in: there is no setting.
  rolane reads the `permissions` of the installation lookup (D3). An answer without them,
  or with a Contents level it does not know, is an error rather than a guess.
- rolane still hands out no token that can write contents, whatever the role. Where the
  installation can, every token for ordinary use (`gh`, `threads`, `reply`, `status`,
  review reads and posting) is minted with the installation's permissions and Contents
  lowered to read; a token that GitHub nevertheless reports as writing is refused.
  Otherwise the mint request lists no permissions.
- The one exception is thread resolution (D8): a token for that repository with Contents
  write and Pull requests write only, minted when there is a thread to resolve and kept
  inside the review backend.
- Opting in does give the app that power: whoever has its private key can mint a fuller
  token and push or merge, so protect the default branch.
- The manifest is private (`public = false`), subscribes to no events and sets no
  webhook, because rolane polls through the API. The name defaults to `rolane-<role>`
  and `--name` overrides it. GitHub lets the user edit it on confirmation. The form posts
  to personal app settings by default or to the organization’s app settings with `--org`.
  The selected owner determines where the private app can be installed. The role still
  identifies the key and config entry.

## Secret storage (D6)

- Private keys live only in the OS keyring (the Rust `keyring` crate: Security.framework
  on macOS, Secret Service on Linux, Credential Manager on Windows), service `rolane`,
  account `<role>`. The `.pem` is never written to disk during `init`.
- Order of effects in `init`: refuse an existing role or key first; run the manifest flow
  (a one-shot server on `127.0.0.1` receives the redirect and checks a random `state`);
  store the key in the keyring before anything else is written, since GitHub shows it
  once; then look up the bot account and write the role to the config file. Once the app
  exists, a failure leaves it on GitHub, and the error says what was stored and how to
  finish by hand. Errors never contain the key, and the webhook and client secrets of the
  conversion answer are discarded.
- Binary-level keyring ACLs mean a locally rebuilt ad-hoc binary must be approved once:
  run `rolane status` after rebuilding on macOS.

## `gh` pass-through (D7)

- `rolane as <role> gh <args...>` runs the provider CLI (`gh` when `provider = "github"`)
  with the role's token injected as `GH_TOKEN`, set in the child's environment only. The
  token lasts one hour and is limited to the one repository `origin` names (D3). For that
  run `GH_HOST` is pinned to `github.com` and `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN` and
  `GITHUB_ENTERPRISE_TOKEN` are removed.
- Only a fixed list of commands runs: `pr`, `issue`, `api`, `run`, `workflow`, `release`
  and `repo view`, plus a lone `--help`, `-h` or `--version`. Anything else, such as
  `auth` (`auth token` prints the token), `alias`, `extension`, `config`, other `repo`
  subcommands and installed extensions, is refused before any config, keyring or network
  access. So is `issue transfer` (also when a flag precedes it), the only allowed
  subcommand that takes a destination repository, which may carry a host.
- The repository is the one resolved from `origin`, whose installation was checked.
  `GH_REPO` is set to it for the installed and the fallback run, replacing any inherited
  value. `-R`, `--repo` and any single-dash cluster containing `R` (`gh` reads `-sR` as
  `-R`) before a `--` are refused. `gh` also takes a repository or host from arguments, so
  before any keyring or network access these are refused: an argument or flag value
  (after `=`, or attached to a short flag) that starts with `scheme://`, `http:` or
  `https:` in any case, unless it is `https://github.com/<owner>/<name>` and below for
  that repository. Values are split on commas, and where any part is a URL every part
  must be such a URL or a number, ignoring quotes around a part (`gh` reads list
  flags as CSV). Also refused: `--branch-repo`
  (the only flag besides `--repo` that takes a repository, found in gh 2.106's `--help`
  for the allowed commands; flags taking "number or URL" are covered by the URL rule);
  and a `repo view` argument other than exactly the pinned `owner/name`, which would
  otherwise accept `HOST/OWNER/REPO`.
- `gh api` additionally refuses `--hostname`, every absolute-URL argument, a
  single-dash cluster containing `H` other than `-H...`, and an `Authorization` or
  `Host` header in any form (`-H=v` included). In a local test with a fake token, an
  absolute URL to another host was reached without the token, and `gh` sent a
  caller-supplied `Authorization` header in place of its own.
- The checks are conservative and match arguments, so they also refuse some harmless
  ones (a `--body` that is a bare URL, a value such as `-Release`). They guard against
  mistakes and the common argument-level routes. They are not a sandbox against whoever
  runs `rolane`: that person controls `gh`'s environment and configuration
  (`GH_BROWSER`, `GH_PAGER`, `GH_EDITOR`, `GH_CONFIG_DIR`, git configuration and the
  like), which can start any program with the token in its environment.
- `gh api` can address any repository on github.com through its REST path or a GraphQL
  query: the installed token is limited to one repository, but the fallback runs as the
  person. Repository-taking arguments added by newer `gh` versions are not known to the
  checks until someone adds them.
- The program is always `gh`; rolane has no exec feature of its own and never prints or
  exports a token.

## Threads and the `APPROVE` guardrail (D8)

- `implementer` replies inline (`Fixed in <sha>.`) and leaves threads open. `threads`
  lists only unresolved threads, filtering client-side on `isResolved`.
- `reviewer` verifies fixes on re-review and passes `resolve_thread_ids` to
  `submit-review`; threads are resolved only after the review POST succeeds.
- Without Contents write (D5, the default), the app does not try. The review body ends
  with a note listing the verified threads (`path:line` and comment URL) for the
  maintainer to resolve; the output names them as `left_to_resolve` with a notice saying
  why, and the command succeeds. This holds for every event, and the note counts as body
  text. The `gh` fallback (D11) resolves as the person, as before.
- Open threads stop a merge on GitHub only where the branch rules require conversation
  resolution.
- `submit-review --event APPROVE` fails, listing any pre-existing unresolved threads
  authored by the current role, unless they are in `resolve_thread_ids` (resolved by
  rolane or left to the maintainer) or `--allow-unresolved` is passed. New non-blocking
  P3 inline comments in the same `APPROVE` review are allowed.
- A thread belongs to the author of its first comment, not of its latest one, so a reply
  by someone else does not hide it. GraphQL names an app's bot `<slug>` where REST says
  `<slug>[bot]`; logins are compared without the suffix and without case.
- A `resolve_thread_ids` entry that is not an unresolved thread of the pull request
  fails the command instead of being skipped. If resolving fails after the post, the
  error says the review was posted (with its URL), and the other threads are still tried.

## Verdicts and inline comments (D9)

- Blocking findings (for example P0, P1, P2 per the repository's `AGENTS.md`) mean
  `REQUEST_CHANGES`. Non-blocking polish (P3) still allows `APPROVE` with inline notes.
- Comments outside a diff hunk are folded into the top-level review body with a
  `path:line` citation, and inline versus folded counts are printed, so GitHub `422`
  responses do not occur.
- Small exact fixes should use ```` ```suggestion ```` blocks.

## Output format (D10)

- Default output is compact, clearly labeled plain text (`thread_id:`, `review_url:`,
  and similar).
- `--json` is available on `threads`, `submit-review`, `reply` and `status`.
- `co-author` prints the exact trailer line.

## Uninstalled repositories (D11)

- Fall back to normal `gh` authentication, with a clear notice, only when the
  installation lookup returns `404` and `GET /app` then confirms the app (D3). Config
  (an unknown `app_id` included), keyring, `401` and network errors never fall back;
  they fail loudly.
- `threads` and `reply` call the GitHub API as the app installation and have no
  fallback: on `NotInstalled` they fail, because `gh` is the only fallback path in v0.1.
- `status` reports each role separately (config, keyring, installation, token) and
  exits non-zero if any is in error; a missing `origin` only skips the installation
  checks.
- `APPROVE` and `REQUEST_CHANGES` are downgraded to a `COMMENT` review (inline comments
  preserved) on any pull request the acting identity authored, and on every review made
  through the fallback, so rolane never gives a verdict in the person's name. The
  `APPROVE` guardrail (D8) judges the requested event, before the downgrade.
- `submit-review` is the one API command with a fallback: on `NotInstalled` it prints
  the notice and runs through the caller's own `gh` login (REST and GraphQL via
  `gh api` with endpoints rolane builds, `GH_HOST` pinned, no role token), as that
  login. It uses the same checks as the installed path. The acting identity is
  `<slug>[bot]` read from `GET /app` there (so a renamed app is recognised without
  editing the config) and `gh api user` here.

## Harness sessions (D18)

`rolane plan <issue> --with claude|codex` and `rolane implement` (or `fix`) find the clone and
start the harness there with a short request that names the issue. They do not read the issue,
follow the session or handle its result; the harness does that with its own tools, skills
and permissions.

- A number means the clone or worktree of the current directory. A URL means the clone in
  `code_roots` whose `origin` is that repository; only folders directly inside a root are
  looked at. None or several is an error.
- Before starting a Claude Code session to plan or implement (from the terminal or
  `watch`), rolane runs `claude auth status --json` and refuses when it is not logged in
  or expired, claiming and starting nothing. Raw stdout is never echoed.
- To plan, Claude Code runs as a background session (`claude --bg`) in plan mode, so it asks
  before it edits.
- To plan from the terminal, Codex runs in the foreground (`codex exec`) with a permission profile that extends
  `:read-only` with network access, which it needs to read the issue. The approval policy
  is `never`, so that no command is approved to run outside the sandbox. The profile exists
  only for that run, so resuming the session needs an explicit `--sandbox`.
- To implement, the harness works in a worktree it creates itself, so the clone's own files
  stay as they are. Claude Code runs as a background session in `auto` permission mode. Codex
  runs in its workspace sandbox (`codex exec --approve-for-me`), where its automatic reviewer
  decides on each command that needs more, such as a commit, the network or the keyring. Modes
  that skip approvals or the sandbox are never used. Only the request, not rolane, tells the
  agent not to merge.
- An implementing Codex session is detached from the terminal and writes to
  `~/.local/state/rolane/implement/<owner>/<name>/<number>.log`, to which later sessions for the
  issue append. A failure after the start shows only there.
- One implementing session per issue: a second is refused while a Codex session holds that log,
  or while `claude agents --json` lists the issue's background session as anything but
  `done`. A session renamed by hand is no longer recognised.
- These are the only limits rolane sets: the person's own harness settings and MCP servers
  apply.
- No role token is minted or passed on. Harnesses are a fixed list; there is no setting for
  another command (D7).
- `--with agy` only plans, through the [Antigravity sidecar](#antigravity-sidecar-d21);
  `implement` refuses it, at the terminal and in comments, before anything is looked up.

## Watching comments (D19)

`rolane watch` runs in the foreground. About once a minute it lists the new issue comments
of each GitHub repository with a clone in `code_roots`, as the `implementer` app, and
skips those without an installation. The app has no webhook (D5), so rolane polls, with
conditional requests. The bot's name is read from GitHub, since an app can be renamed.

- A command is read only from the start of a comment: `@<bot>` or `rolane`, then
  `plan|implement|fix [it] with claude|codex|agy [notes]`. A comment that addresses the bot
  otherwise, or holds two commands, gets one reply with the accepted forms. Quotes, code
  and later mentions do not count.
- A comment counts only if a person wrote it, on an issue, without an app in between, and
  that person is `maintainer` from the config file.
- `seen.json` in `~/.local/state/rolane/watch` records, per repository, how far comments
  have been dealt with. A comment is recorded before anything is done with it, so a
  command is started at most once; one lost to a crash in between has to be asked again.
  A repository seen for the first time has its comments taken as history.
- A command gets the eyes reaction, a session (D18) and a reply. Unlike at the terminal, a
  Codex plan is detached and writes to
  `~/.local/state/rolane/plan/<owner>/<name>/<number>-<comment>.log`.
- A plan with `agy` is queued, and the reply says so; `implement` with `agy` gets a reply
  that it is refused, and no reaction.
- Replies name no path, log or local reason; the terminal, or the log of a watcher run as
  a service, does. A failed reply is not repeated.
- A failure of one repository is reported and the others are still asked. A rate limit
  ends the round, leaving later comments for the next, which waits as long as GitHub says,
  or doubles from two minutes up to a quarter hour. Refused credentials, an unknown app ID or a record that cannot be
  read or saved stop the watch, as does a keyring error at the start (D11).
- A lock file keeps a second watcher from starting. A dry run takes no lock, writes no
  file and changes nothing on GitHub.
- `state.json` next to `seen.json` records whether the watcher has read its key yet, and
  its last error with the time: a failed request or start, a rate limit, a clone that
  cannot be read, or what ended the watch. `rolane status` reads it and counts the watcher
  as running while its lock is held. A watcher that waits for the keyring, as macOS makes a
  new binary do (D6), shows as starting. The watcher does not change the exit status of
  `status`.
- `rolane watch --as-service`, which the login service runs, writes what it would print,
  each line with its time, to `~/Library/Logs/rolane/watch.log`, and gives that file to
  the harness programs to print to. Past 1 MiB the log is copied to `watch.log.old`, which
  replaces the one before, and emptied.

## Running at login (D20)

On macOS a per-user LaunchAgent, `dev.edudar.rolane.watch`, runs `rolane watch
--as-service` at login.

- It starts rolane by a path that an upgrade keeps: Homebrew's
  `<prefix>/opt/rolane/bin/rolane` instead of the versioned folder in its Cellar.
- It passes on only the `PATH` of the shell that installed it, without relative folders,
  so that the watcher finds `git` and the harnesses. No other variable or token is
  written.
- launchd starts the watcher again when it ends, at most every five minutes, and leaves
  the sessions it started running.
- launchd is given no output file, since it never trims one.
- `rolane watch install` writes and loads the agent, replacing an installed one. It
  installs nothing when the config cannot start a watcher or one started by hand runs (an
  installed agent then stays loaded), and leaves no agent that `launchctl` refused.
- `rolane watch uninstall` unloads the agent and deletes it, its log files and
  `~/.local/state/rolane/watch`. Session logs of plans and implementations stay. While a
  watcher started by hand runs, its records stay too.
- The key is read at each start, so a new binary waits for the person to allow it (D6),
  which `rolane status` shows as starting. Nothing restarts the watcher after an upgrade;
  the next login or `install` does.

## Antigravity sidecar (D21)

The Antigravity desktop app lets only its
[sidecars](https://antigravity.google/docs/sidecars) create conversations, with
`agentapi new-conversation`. rolane queues a job, and a sidecar that runs rolane itself
creates the conversation, so the job format has one owner.

- The queue is in `~/.local/state/rolane/antigravity`, readable by the user alone. A job
  holds the command (`plan`), the repository, the issue, the clone and the notes. It
  appears only once written, and is taken out before anything is done for it.
- `rolane sidecar install` writes `~/.gemini/config/sidecars/rolane-plan/sidecar.json`,
  with `read_file(<clone>)` for each GitHub clone in `code_roots`, `read_url(github.com)`
  and `execute_url(github.com)`. The prompt asks the browser agent to open the issue
  directly so planning does not depend on search indexing. Antigravity checks
  [browser navigation separately from URL reads](https://antigravity.google/docs/permissions/).
  The sidecar requests no download grant. It omits workspace folders because the app
  allows writes there. It passes on the shell's `PATH` to find `git`. The maintainer turns it on
  in the app, which shows the permissions; rolane never edits the app's config or
  projects. `sidecar uninstall` removes the file and keeps the queue.
- A conversation gets the permissions of the sidecar's own project, on top of the app's
  global preset and allow rules. A sidecar cannot declare deny rules, so the maintainer
  adds `command(*)`, `write_file(*)` and `mcp(*)` to that project. Nothing is created
  while one is missing. rolane reads them from the app's `config.json` and project file,
  whose layout is not documented: anything unexpected counts as unreadable.
- `rolane sidecar run` is what the app starts, and refuses to run elsewhere. One run at a
  time looks at the queue every two seconds. It checks a job's repository, clone, read
  grant and deny rules again, and creates a conversation titled with the issue.
- While a rule is missing or unreadable, jobs wait. A job that fails its checks or its
  creation is moved to `failed/` with the reason and is not tried again. `agentapi` is
  stopped after a minute. A job left taken by a stopped run is set aside, since its
  conversation may exist: a job creates at most one.
- On macOS and Linux the run ends once the process that started it has ended, so that one
  left behind by a crashed app takes no job. Windows does not tell it.
- `plan --with agy` takes the clone from `code_roots`, not a worktree it is run in, and
  refuses while the sidecar's project lacks a deny rule or the clone's read grant. Before
  the sidecar is first turned on there is no project to check: the job is queued, and
  nothing is created until the rules are there. It says when a job waits because the
  sidecar is not installed or off, or the app is closed, which it tells from the lock the
  running sidecar holds.
- What the sidecar prints is its log in the app.

## Code scanning (D16)

`.github/workflows/codeql.yml` runs CodeQL on `main` only: daily and on manual dispatch,
never on a push or pull request. It analyzes `actions`, `javascript-typescript`, `python`
and `rust` without a build. A scheduled run skips the analysis when `main` is still at the
commit of the workflow's last successful run there; `.github/scripts/codeql_due.py`
decides, and fails the run if it cannot read the earlier runs. A manual run of `main`
always analyzes, and one of another branch does nothing. CodeQL default setup stays off.

## Coverage (D17)

The Linux x64 CI check runs the tests with `cargo llvm-cov nextest` in place of
`cargo test`; the other platforms run `cargo test`. [Covane](https://covane.edudar.dev)
turns the coverage and JUnit results into the job summary and the `covane-report`
artifact. `.config/nextest.toml` holds the `ci` profile that writes the JUnit file, and
`.covane.json` sets the report's hue and icon.

The coverage export is a separate step that also runs after failed tests, so a failing
check still gets its summary. If the tests do not compile, there is nothing to export and
the check fails without a summary.

On pushes to `main`, once every platform's check has finished, a separate job stores the
run on the `covane-data` branch and deploys the report to GitHub Pages. A failed check is
published too. Only that job can write to the repository or to Pages. Coverage has no
minimum and never fails a check.

## Test layout (D13)

- Rust production code lives exclusively in `src/` with no `#[cfg(test)]` blocks, `#[path]`
  test declarations, or test-support files. `src/lib.rs` exposes the crate's module
  interfaces for tests (`publish = false`), and `src/main.rs` is a thin binary entry
  point.
- Rust tests and test doubles live under `tests/`:
  - `tests/cli.rs` covers black-box CLI subprocess behavior via `CARGO_BIN_EXE_rolane`.
  - `tests/suite/main.rs` is a single integration test harness hosting module test suites
    and shared test doubles under `tests/suite/support/`, so Cargo compiles one test
    binary instead of one per module.
- JavaScript tests may live alongside their source modules. `site/worker.test.mjs` covers
  the website Worker with `node --test` ([distribution](DISTRIBUTION.md#website)).
- Python tests live under `tests/`:
  - `tests/release/test_validate_release.py` covers the rules a manual publish must pass
    with `python3 -B -m unittest discover -s tests/release`
    ([distribution](DISTRIBUTION.md#publishing-an-existing-release)).
  - `tests/codeql/test_codeql_due.py` covers the scheduled skip rule with
    `python3 -B -m unittest discover -s tests/codeql`
    ([code scanning](#code-scanning-d16)).
- Test the behavior available through each module's public interface. Add a narrow seam
  when needed to exercise a behavior without a real keyring, network or process.
