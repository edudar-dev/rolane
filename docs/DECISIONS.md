# Decisions

Compact ledger of settled and superseded choices. Cite decisions by ID. Current
behaviour is described in [ARCHITECTURE.md](ARCHITECTURE.md), releases and the website in
[DISTRIBUTION.md](DISTRIBUTION.md), and planned work in
[GitHub issues](https://github.com/edudar-dev/rolane/issues).

| ID | Decision | Status | Rationale and detail |
|---|---|---|---|
| D1 | One `rolane` binary with role-scoped subcommands and optional `argv[0]` symlinks | Active | [Command line](ARCHITECTURE.md#command-line-d1) |
| D2 | Roles are configured names backed by a provider; v0.1 presets are `reviewer` and `implementer` | Active | Other presets wait until these have been exercised ([roles](ARCHITECTURE.md#roles-and-repository-detection-d2)) |
| D3 | The app installation is looked up per request; no `installation_id` is stored | Active | Works across personal accounts and organizations ([routing](ARCHITECTURE.md#installation-routing-d3)) |
| D4 | `implementer` owns pull requests and replies; commits stay human-authored with a `Co-authored-by` trailer | Active | [Ownership](ARCHITECTURE.md#git-and-pull-request-ownership-d4) |
| D5 | Least-privilege app permissions; no handed-out token writes contents | Active | Neither bot can push to `main` or merge by default ([permissions](ARCHITECTURE.md#app-permissions-and-tokens-d5)) |
| D6 | Private keys live only in the OS keyring | Active | [Secret storage](ARCHITECTURE.md#secret-storage-d6) |
| D7 | `gh` runs through an allowlisted pass-through pinned to one repository | Active | Guards against mistakes; not a sandbox ([pass-through](ARCHITECTURE.md#gh-pass-through-d7)) |
| D8 | `reviewer` resolves verified threads where allowed, and `APPROVE` is guarded by open ones | Active | [Threads](ARCHITECTURE.md#threads-and-the-approve-guardrail-d8) |
| D9 | Blocking findings request changes; comments outside a diff hunk fold into the body | Active | GitHub rejects out-of-hunk comments ([verdicts](ARCHITECTURE.md#verdicts-and-inline-comments-d9)) |
| D10 | Labeled plain text by default, `--json` on request | Active | [Output](ARCHITECTURE.md#output-format-d10) |
| D11 | Fall back to the person's `gh` login only when the app is confirmed not installed | Active | Never give a verdict in the person's name ([fallback](ARCHITECTURE.md#uninstalled-repositories-d11)) |
| D12 | v0.1 is the core CLI with CI; release packaging waits for real-PR dogfooding | Superseded by D14 | Dogfooding is done across several projects |
| D13 | Rust tests and test doubles live under `tests/` | Active | [Test layout](ARCHITECTURE.md#test-layout-d13) |
| D14 | GitHub Releases is the source of truth for every install channel, built with `cli-pack` | Active | Same pipeline as covane ([distribution](DISTRIBUTION.md#releases-and-channels)) |
| D15 | The website is one Cloudflare Worker on `rolane.edudar.dev`, set up as covane's is | Active | [Website](DISTRIBUTION.md#website) |
| D16 | CodeQL runs on `main` only, daily and when it has changed, in place of default setup | Active | Default setup also ran on every pull request ([code scanning](ARCHITECTURE.md#code-scanning-d16)) |
| D17 | Coverage is measured on Linux x64 only, reported with Covane and published from `main` | Active | One platform avoids running the suite twice ([coverage](ARCHITECTURE.md#coverage-d17)) |
| D18 | rolane hands an issue to a harness and leaves the work to it | Active | Harnesses already read issues and have skills for the work ([sessions](ARCHITECTURE.md#harness-sessions-d18)) |
| D19 | `rolane watch` polls for the maintainer's issue comments; a strict command at the start of one starts a session | Active | No server to run, and only one person can start work ([watching](ARCHITECTURE.md#watching-comments-d19)) |
| D20 | On macOS the watcher runs at login as a per-user LaunchAgent that rolane installs and removes; other systems use their own service manager | Active | A login service needs no terminal and no privileges ([running at login](ARCHITECTURE.md#running-at-login-d20)) |
| D21 | Antigravity conversations come from a local queue and rolane's own sidecar, held to reading by deny rules the maintainer adds | Active | Only a sidecar can create conversations in the app, and it cannot declare deny rules ([sidecar](ARCHITECTURE.md#antigravity-sidecar-d21)) |
