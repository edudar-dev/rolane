<img src="https://raw.githubusercontent.com/edudar-dev/rolane/main/assets/icons/rolane.svg" alt="" width="64" height="64">

# rolane

[![rolane line and region coverage](https://edudar-dev.github.io/rolane/badge.svg)](https://edudar-dev.github.io/rolane/)

`rolane` is a small, forge-agnostic command-line tool that gives coding agents scoped
SDLC role identities. Instead of every agent sharing your personal credentials, each
role (for example `reviewer` or `implementer`) acts as its own bot account with only the
permissions that role needs. Each role is backed by a GitHub App.

Status: early development, at version 0.3. Every command under [Commands](#commands) is
implemented.

Website: <https://rolane.edudar.dev>

## Installing

rolane runs on macOS (Apple silicon and Intel), Linux (`x64` and `arm64`) and Windows
(`x64`). The Linux binaries are statically linked, so they do not depend on the
distribution's C library. Every way of installing below delivers the binaries of a
[GitHub release](https://github.com/edudar-dev/rolane/releases).

### Package managers

Homebrew, on macOS and Linux:

```bash
brew install edudar-dev/rolane/rolane
```

The formula comes from rolane's own tap, not from Homebrew's, so Homebrew may ask you to
confirm that it should trust it.

npm, on every platform above, with Node.js 18 or newer:

```bash
npm install --global @edudar.dev/rolane
```

[uv](https://docs.astral.sh/uv/), from PyPI, on every platform above:

```bash
uv tool install rolane
```

### Install scripts

macOS and Linux:

```bash
curl -fsSL https://github.com/edudar-dev/rolane/releases/latest/download/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://github.com/edudar-dev/rolane/releases/latest/download/install.ps1 | iex
```

The installers verify the archive against the release's `SHA256SUMS.txt`. `install.sh`
installs to `~/.local/bin` and says so if that is not on your `PATH`; `install.ps1`
installs to `%LOCALAPPDATA%\rolane\bin` and adds it to your user `PATH`. Set
`ROLANE_INSTALL_DIR` to install elsewhere, or `ROLANE_VERSION` (for example `v0.3.0`) to
install a particular release.

To install by hand, download the archive for your platform and `SHA256SUMS.txt` from the
release, check it with `sha256sum --ignore-missing -c SHA256SUMS.txt` (on macOS,
`shasum -a 256` with the same options) and put `rolane` on your `PATH`.

### macOS

The macOS binaries are not signed or notarized. If a browser downloaded the archive,
Gatekeeper may block the binary; `xattr -d com.apple.quarantine rolane` allows it.
Keychain access is approved per binary, so after an upgrade run `rolane status` and allow
it again.

### Role symlinks

Installing does not create the optional `rolane-<role>` and `gh-<role>` symlinks (see
[Commands](#commands)). On macOS and Linux, with `rolane` on your `PATH`, create the ones
you want next to it. This does not work with an npm install, whose launcher always starts
the binary as `rolane`, so a symlink to it selects no role.

```bash
cd "$(dirname "$(command -v rolane)")"
ln -s rolane rolane-reviewer   # rolane-reviewer threads 7
ln -s rolane gh-reviewer       # gh-reviewer pr view 7
```

## Role model

A role is a named identity configured in `~/.config/rolane/config.toml`:

```toml
[roles.reviewer]
provider = "github"
app_id = 123456
slug = "myname-reviewer"
bot_user_id = 123456789

[roles.implementer]
provider = "github"
app_id = 234567
slug = "myname-implementer"
bot_user_id = 234567890
```

Private keys never live in the file. They are stored in the OS keyring under service
`rolane` and account `<role>`. The presets are:

- `reviewer`: submits native reviews with inline comments and reports the threads it has
  verified, resolving them if you allow it (see
  [Resolving threads](#resolving-threads)). Permissions: Pull requests R/W, Contents R,
  Issues R.
- `implementer`: opens PRs, comments and replies to review threads. Permissions: Pull
  requests R/W, Issues R/W, Contents R, Checks R.

With these default permissions neither bot can push to `main` or merge. Commits stay
human-authored and carry a `Co-authored-by` trailer for the implementer bot. See
[docs/ARCHITECTURE.md](https://github.com/edudar-dev/rolane/blob/main/docs/ARCHITECTURE.md).

## Commands

```text
rolane init <role> [--org LOGIN] [--name NAME]  create and install the role's GitHub App
rolane plan <issue> --with claude|codex|agy
                                         start a session that plans an issue
rolane implement <issue> --with claude|codex
                                         start a session that implements an issue (or: fix)
rolane watch [--dry-run]                 start sessions from your comments on issues
rolane watch install|uninstall           run watch at login, or stop doing so (macOS)
rolane sidecar install|uninstall         add or remove the Antigravity sidecar
rolane status [--repo o/r] [--json]      show roles and check repo-scoped token minting
rolane as <role> submit-review <PR> --head <SHA> --event <APPROVE|REQUEST_CHANGES|COMMENT>
        [--repo o/r] [--dry-run] [--allow-unresolved] [--json]
        [--body JSON | --body-file PATH]
rolane as <role> threads <PR> [--repo o/r] [--json]
rolane as <role> reply <THREAD_ID> [--repo o/r] [--json]
        [--body TEXT | --body-file PATH]
rolane as <role> co-author               print the Co-authored-by trailer line
rolane as <role> gh <args...>            run `gh` as the role
```

Optional symlinks map onto the same commands by `argv[0]`: `rolane-<role> <cmd>` runs
`rolane as <role> <cmd>`, and `gh-<role> <args...>` runs `rolane as <role> gh <args...>`.

## Creating a role

`rolane init <role>` creates the role's GitHub App and records the role. Only the
`reviewer` and `implementer` presets exist; any other name fails with a message
saying so. The app is private and belongs to your personal account by default.
Use `--org <login>` to create it under a GitHub organization and `--name <name>` to
choose its initial name. You can use either option independently.

```sh
rolane init reviewer --org example-team --name "Example Team Reviewer"
```

1. rolane starts a one-shot web server on `127.0.0.1` (an ephemeral port, loopback only)
   and opens your browser on a local page that posts the app manifest to GitHub.
2. On GitHub, check the app name and press `Create GitHub App`. The name starts as
   `rolane-<role>` by default. App names are unique across GitHub, so change it if taken (for
   example `myname-reviewer`).
3. GitHub redirects back to the local server. rolane checks a random `state` token,
   exchanges the one-time code for the app, and stores the private key straight in the OS
   keyring (service `rolane`, account `<role>`). The key is never written to disk and
   never printed; the webhook and client secrets in GitHub's answer are discarded.
4. rolane opens `https://github.com/apps/<slug>/installations/new`. Choose the
   repositories and install.
5. rolane looks up the numeric id of the bot account `<slug>[bot]` and adds the role
   (`provider`, `app_id`, `slug`, `bot_user_id`) to `~/.config/rolane/config.toml`,
   keeping the other roles. Rewriting the file drops comments.

It gives up if GitHub has not redirected back within 10 minutes. rolane starts your
browser without waiting for it and always prints each address on standard error
(`If no browser appeared, open this address: ...`), so you can open it by hand when the
opener fails, for example over SSH; if the opener cannot even start, the line says so.
`init` refuses a role that is already in the config file or already has a key in the
keyring, so it never replaces a working identity; remove the old role and key first to
start over.

If anything fails after step 3 the app exists on GitHub, and the error says what was
stored and what to do: when the key cannot be stored, delete the app and run `init`
again; when only the config write or the bot lookup fails, the key stays in the keyring
and the error prints the `[roles.<name>]` section to add by hand.

A private app can only be installed on the account that owns it. Use `--org` for
organization repositories. To use an existing personal app there, open its settings
on GitHub (Settings, Developer settings, GitHub Apps, then the app's `Advanced` page)
and either make it public, which lets it be installed on your account and on
organizations, or transfer it to the organization, which keeps it private but removes
it from your personal repositories. A public app can be installed by anyone on their own
repositories; that gives them no access to yours, but it cannot be made private again
while another account has it installed. Then install it and check with `rolane status`.

## Repository detection

Commands that take `--repo owner/repo` otherwise read the `origin` remote. `origin` must
be an HTTPS or SSH URL on `github.com`, `gitlab.com`, `bitbucket.org` or `codeberg.org`,
so SSH host aliases need `--repo`. Roles act through GitHub Apps, so an `origin` on
another provider is refused with a message naming it; pass `--repo` to name the GitHub
repository instead.

## Status

`rolane status [--repo o/r] [--json]` checks every configured role, so a bad role does
not hide the others. Per role it prints labeled lines:

```text
repository: my-org/widget

role: reviewer
  config: ok
  keyring: key found
  installation: found
  token: minted

watcher: running
  last_error: none
```

`installation` is `found`, `not installed; gh falls back to normal authentication`, or
an `error:`; a step that could not run is `skipped:`. It never prints a key or token.
`status` exits non-zero if any role has an error, and fails when no roles are
configured. Without a usable repository the installation checks are skipped. On macOS,
run it once after a local rebuild to approve the new binary's Keychain access (D6).

`watcher` says whether [`rolane watch`](#watching-issue-comments) runs on this computer:
`running`, `not running`, or `starting` while it waits for the keyring. `last_error` is
the last thing that went wrong with it, with the time in UTC, kept after it stops. Neither
changes the exit status of `status`.

## Planning an issue

`rolane plan <issue> --with claude|codex|agy` starts an agent session for your clone of the
issue's repository and asks it to plan the work. The agent reads the issue itself.

- **Claude Code** runs in the background, and the command returns at once. It is in plan
  mode, so it stops for your approval before it edits. `claude agents` lists the session,
  named like `widget#7`.
- **Codex** runs in the terminal until it prints the plan, in a read-only sandbox. It prints
  a session id. `codex resume <id> --sandbox workspace-write` continues from there and lets
  Codex edit; without `--sandbox`, Codex cannot reopen the session.
- **Antigravity** (`agy`) creates a conversation in the desktop app, through a
  [sidecar you set up once](#antigravity).

```sh
rolane plan https://github.com/my-org/widget/issues/7 --with claude   # from anywhere
rolane plan 7 --with codex                                 # from a clone of the repository
```

For an issue URL, rolane finds your clone by its `origin`, whatever the folder is called.
List the folders that hold your clones at the top of `~/.config/rolane/config.toml`, above
the roles:

```toml
code_roots = ["~/code"]
```

### Antigravity

Only a sidecar of the Antigravity app can create conversations in it, so `plan --with agy`
queues a job and a sidecar that runs rolane takes it. It needs `code_roots` (above).

1. Run `rolane sidecar install`. It requests permission to read each clone in
   `code_roots` and to read and browse `github.com`.
2. In the app, turn on `rolane plan` on the Automations page, after reviewing those
   permissions. The app makes a project named `rolane-plan` for it.
3. In that project's settings, add three deny rules: `command(*)`, `write_file(*)` and
   `mcp(*)`. Without them the app's global settings let an agent change files, and rolane
   starts nothing.

- The conversations appear under the `rolane-plan` project in the app's sidebar, not under
  your clone's project.
- A job queued while the app is closed, or before the sidecar is on, starts later;
  `plan` says what it waits for.
- The browser agent opens the issue directly. If its
  [browser profile](https://antigravity.google/docs/browser/#browser-profiles-and-cookies)
  is signed in to GitHub, it can read private issues you can access and act as you on
  GitHub. For public issues, use a profile signed out of GitHub to avoid that access.
- If you installed the sidecar before it requested `execute_url(github.com)`, run
  `rolane sidecar install` again, then turn the sidecar off and on to review the new
  permissions. Repeat these steps after adding a clone or changing the `PATH` to `git`.
- A job that fails is kept with its reason in `~/.local/state/rolane/antigravity/failed`,
  and is not tried again. The sidecar's log in the app says what it did.
- `rolane sidecar uninstall` removes the sidecar. The app keeps its project and rules.
- `implement --with agy` is not supported yet.

## Implementing an issue

`rolane implement <issue> --with claude|codex`, or `rolane fix`, takes the same issue numbers
and URLs. The agent works in a new worktree, so your clone's files stay as they are, and
finishes with a pull request for you to merge. If something blocks it, it stops and says so.
The command returns at once and the session goes on without the terminal. A second one for
the same issue is refused while the first still works.

- **Claude Code** runs in `auto` permission mode. `claude agents` lists the session, and
  `claude attach <id>` opens it, also while it works. Run `claude` once in a new clone first
  to accept its trust question.
- **Codex** runs in its workspace sandbox with automatic approval review. rolane prints where
  its output goes. Each session's output starts with its id and follows that of earlier
  sessions for the issue. Once it has finished, open the session in the Codex app or with
  `codex resume <id>`.

## Watching issue comments

`rolane watch` stays in the terminal and starts a session when you ask for one in a comment
on an issue, so you can ask from your phone:

```text
rolane plan it with codex
@myname-implementer fix with claude Keep the change small.
```

A command stands at the start of the comment: the implementer bot's `@` name or plain
`rolane`, then `plan`, `implement` or `fix`, optionally `it`, then `with claude`,
`with codex` or `with agy`, which only plans. The rest goes to the agent as your notes, and
cannot turn planning into editing. The bot reacts with eyes and replies with what it
understood. A comment that addresses it in any other way starts nothing and is answered
with the accepted forms.

It needs the `implementer` role and, next to `code_roots` above the roles, your GitHub
login:

```toml
code_roots = ["~/code"]
maintainer = "octocat"
```

- Only your comments on issues count, not those of other people, bots or apps acting for
  you, nor comments on pull requests.
- It watches the GitHub repositories with a clone in `code_roots` where the implementer
  app is installed, about once a minute. Comments made while it was not running are
  handled when it starts again, except those already there when it first sees a
  repository. Editing a comment does nothing.
- `rolane watch --dry-run` says what it would start and changes nothing.
- Sessions start as with `rolane plan` and `rolane implement`, except that a Codex plan
  runs apart from the terminal, into
  `~/.local/state/rolane/plan/<owner>/<name>/<number>-<comment>.log`.
- Replies never say anything about your computer. Why a session did not start is printed
  in the terminal, or in the log of a watcher run at login.

### Running the watcher at login

On macOS, `rolane watch install` starts the watcher now and at every login, without a
terminal. It needs the same settings as `rolane watch`, and refuses while one runs in a
terminal. `rolane status` says whether it runs and what last went wrong.

- The service gets the `PATH` of the shell you install it from, to find `git` and the
  harnesses, and no other variable of that shell. Install again after that changes.
- What the watcher would print, and what the harnesses print to it, is in
  `~/Library/Logs/rolane/watch.log`. The log starts anew past 1 MiB and one earlier file is
  kept. rolane writes no key or token there.
- macOS lets each rolane binary use your key separately (D6). When it asks, choose
  `Always Allow`. Until then the watcher waits, and `rolane status` shows
  `watcher: starting`.
- After an upgrade the running watcher goes on as the old version until you log in again.
  `rolane watch install` starts the new one at once.
- A watcher that stops with an error is started again, at most once in five minutes.

`rolane watch uninstall` stops the service and removes it, its log and the watcher's
records in `~/.local/state/rolane/watch`. Sessions already started go on, and their logs
stay. A later watcher takes the comments it then finds as history.

### Under a service manager

On Linux and Windows, run `rolane watch` under the system's own service manager to keep
it going without a terminal. With systemd, save this as
`~/.config/systemd/user/rolane-watch.service`, with the path that `command -v rolane`
prints and a `PATH` that holds `git` and your harnesses, then run
`systemctl --user enable --now rolane-watch`. `KillMode=process` leaves the sessions it
started running when it stops.

```ini
[Unit]
Description=rolane watch

[Service]
ExecStart=%h/.local/bin/rolane watch
Environment=PATH=%h/.local/bin:/usr/local/bin:/usr/bin:/bin
Restart=on-failure
RestartSec=300
KillMode=process

[Install]
WantedBy=default.target
```

On Windows, create a task in Task Scheduler that runs `rolane watch` when you log on, and
turn off the setting that stops a task after some days.

## Threads and replies

`rolane as <role> threads <PR> [--repo o/r] [--json]` lists the unresolved review threads
of a pull request, every page of them. Each thread is a block of labeled lines, the
`thread_id` first (the value `reply` takes) and the latest comment last; continuation
lines of a multi-line comment are indented:

```text
thread_id: PRRT_example1
location: src/lib.rs:12
author: octocat
url: https://github.com/my-org/widget/pull/7#discussion_r1
comment: Please rename this.
  It shadows the module.

thread_id: PRRT_example2
location: src/main.rs (outdated, originally line 40)
author: octocat
url: https://github.com/my-org/widget/pull/7#discussion_r2
comment: Is this still needed?
```

With nothing open it prints `unresolved_threads: 0`. An outdated thread no longer maps
onto the diff, so it is marked as such rather than given a current line.

`rolane as <role> reply <THREAD_ID> [--repo o/r] [--json]` posts a reply and
leaves the thread open for the reviewer. It prints `thread_id:`, `comment_id:` and `url:`.

Both `reply` and `submit-review` read UTF-8 from standard input by default. Use either
`--body` for inline text or `--body-file` for a file. Both commands trim trailing whitespace
and reject blank input. Run `rolane as reviewer submit-review --help` for the review JSON
format.

```sh
rolane as implementer reply PRRT_example --body "Fixed in abc1234."
rolane as implementer reply PRRT_example --body-file /tmp/reply.md
printf '%s\n' 'Fixed in abc1234.' | rolane as implementer reply PRRT_example
```

`threads` and `reply` use the role's app installation. If the app is absent from the
repository, both commands fail without falling back to your own credentials.

## Submitting a review

`rolane as <role> submit-review <PR> --head <SHA> --event <APPROVE|REQUEST_CHANGES|COMMENT>`
takes one JSON object. Both body flags expect the entire object, including the `body` field.

```sh
rolane as reviewer submit-review 42 --head abc1234 --event COMMENT --body-file /tmp/review.json
```

Example review:

```json
{
  "body": "Two blocking issues, one nit.",
  "comments": [
    {"path": "src/lib.rs", "line": 12, "body": "P1: this loses the error."},
    {"path": "src/lib.rs", "start_line": 20, "line": 24, "side": "RIGHT",
     "body": "P3: nit. Use a named constant."}
  ],
  "resolve_thread_ids": ["PRRT_example1"]
}
```

- `body` is required and may be an empty string. A `REQUEST_CHANGES` or `COMMENT` review
  needs a non-empty body (counting comments folded into it and the note about threads,
  see below) or at least one inline comment; an `APPROVE` may be empty, unless it is
  posted as `COMMENT` (check 5).
- `comments` is optional. Each has `path`, `line` (a positive integer) and `body`;
  `start_line` makes a range ending at `line`; `side` is `"LEFT"` (the old file) or
  `"RIGHT"` (the default). Lines are in the file version `side` names.
- `resolve_thread_ids` is optional: the `thread_id`s from `threads` whose fixes you have
  verified. They are resolved only after the review is posted, or listed in it for you to
  resolve (see [Resolving threads](#resolving-threads)).
- Unknown fields and invalid values are errors that name the field, so a typo never
  drops a comment quietly.

Flags: `--head` is the commit the review was written against, in full or as an
abbreviation of at least 7 hex digits. The command fails if the pull request head has
moved. `--dry-run` reads the pull request, diff and threads, prints what would be
posted and writes nothing. `--allow-unresolved` and `--json` are described below.

Checks, in order:

1. The head still equals `--head`.
2. `APPROVE` fails, listing them as `thread_id:` and `path:line`, if this role still
   has unresolved threads it opened that are not in `resolve_thread_ids`, unless
   `--allow-unresolved` is passed. New comments, `P3` nits included, in the same
   `APPROVE` are fine, and other people's threads never block. `REQUEST_CHANGES` and
   `COMMENT` are not guarded.
3. Every id in `resolve_thread_ids` must be an unresolved thread of this pull request;
   otherwise the command fails rather than skip it.
4. Comments that the diff does not show (a line outside every hunk, a file that is not
   in the diff, a range across hunks) cannot be inline, because GitHub answers `422`.
   They are appended to the review body with a `` `path:line` `` citation, and the
   counts say so.
5. `APPROVE` and `REQUEST_CHANGES` are posted as a `COMMENT` review, with its inline
   comments, on a pull request this identity authored (GitHub refuses them) and whenever
   the app is not installed, so no verdict is ever given in your name. A notice says so
   on stderr and in the output.

Output is labeled lines: `review_url:`, `event:` (with `(requested APPROVE)` after a
downgrade), `notice:`, `inline:`, `folded:` and `resolved:` counts, plus
`left_to_resolve:` with the ids when threads were left to you. With `--json` the same
facts are one object (`resolved` and `left_to_resolve` list the ids; `downgraded` is a
boolean). A dry run prints `dry_run: true`, the head, `would_resolve:`,
`left_to_resolve:` if any, each comment and the body.

If the review is posted but a thread cannot be resolved, the command exits non-zero and
the error says the review WAS posted, with its URL and the failing ids; the other
threads are still attempted. If posting fails, no thread is resolved. The error says
"was not posted" only when GitHub refused the request (a 4xx answer). After a timeout, a
server error, an unreadable answer or a failing `gh` it says the review may have been
posted and to check the pull request before retrying (`gh` does not tell a refusal from
a lost call).

The role acts through its app installation. If the app is not installed on the
repository, a notice on stderr says so and the command runs as your own `gh` login: it
calls `gh api` with fixed endpoints that rolane builds, with `GH_HOST` pinned to
`github.com`, and the review is by you, always as `COMMENT`. `threads` and `reply` have
no such fallback.

### Resolving threads

GitHub lets an app resolve a review thread only if it may write repository contents, which
the presets do not ask for. So by default `submit-review` does not try: it ends the review
body with a note listing each verified thread (`path:line` and comment URL) and asking for
it to be resolved, says so in a notice and in `left_to_resolve`, and exits successfully.
`APPROVE` treats the listed threads as accounted for, so they may still be open after an
approval. GitHub blocks a merge on open threads only when the branch rules require
conversation resolution. In a repository without the app, your own `gh` login resolves
them as before.

To have the role resolve them itself, open its app's settings on GitHub, set Repository
permissions, Contents to `Read and write`, save, and then accept the new permission on
each installation. There is nothing to change in rolane.

Understand what that grants. rolane uses it only to resolve threads, with a short-lived
token for the one repository that it never hands out: `gh`, `threads`, `reply`, `status`
and the rest of a review still get tokens that can only read contents. The app itself,
however, can then write to the repository, and anyone with its private key could mint a
fuller token and push or merge. Protect the default branch with branch rules before opting
in.

## The gh pass-through

`rolane as <role> gh <args...>` (or the `gh-<role>` symlink) runs `gh` on the `origin`
repository with the role's token as `GH_TOKEN` in the child environment only. The token
lasts one hour, is limited to that one repository and cannot write its contents. For that
run `GH_HOST` is pinned to `github.com`, other `gh` credentials in the environment
(`GITHUB_TOKEN` and the enterprise ones) are removed, and `GH_REPO` is set to the
`origin` repository, so run it from that clone.

Only these commands run: `pr`, `issue`, `api`, `run`, `workflow`, `release` and
`repo view`, plus a lone `--help` or `--version`. Everything else is refused before any
credential is touched, including `auth`, `alias`, `extension`, `config` and installed
extensions. Also refused are `issue transfer`, `-R`/`--repo` (clusters like `-sR`
included), `--branch-repo` and any argument or flag value that starts with a URL scheme
(`https://`, `https:/`, `http:` ...) unless it is on `https://github.com` in the `origin`
repository; comma lists are checked part by part, quotes around a part ignored.
`repo view` takes no repository argument, or exactly the `origin` one as `owner/name`.
`gh api` also refuses `--hostname`, absolute URLs and `Authorization` or `Host` headers.
The checks are conservative, so a `--body` that is a bare URL is refused too.

These checks guard against mistakes and the common argument-level routes; they are not a
sandbox. Whoever runs `rolane` controls the environment and configuration of `gh`
(`GH_BROWSER`, `GH_PAGER`, `GH_EDITOR`, `GH_CONFIG_DIR`, git configuration and similar),
and those can start any program with the token in its environment. `gh api` can address
any repository on github.com: the installed token is limited to one repository, but the
fallback runs as you. Repository arguments added by newer `gh` versions are not known to
the checks.

`gh` keeps your terminal and its exit status is rolane's. If the role's app is not
installed on the repository, `gh` runs with your normal authentication after a notice on
stderr; every other failure (config, keyring, network, `401`) stops without running
`gh`.

## Build and test

Requires a stable Rust toolchain (1.100.1 or newer) and a C compiler, which the TLS and
signing library is built with.

```bash
cargo build
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -- --help
cargo run -- as reviewer --help
```

The [website Worker](https://github.com/edudar-dev/rolane/blob/main/docs/DISTRIBUTION.md#website)
in `site/` has its own tests, which need Node.js 22.12 or newer:

```bash
node --test site/worker.test.mjs
```

## License

MIT. See [LICENSE](https://github.com/edudar-dev/rolane/blob/main/LICENSE).
