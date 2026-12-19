# Working on rolane

Instructions for every coding agent and contributor in this repository. This file is the
single source: Claude Code reads it through `CLAUDE.md`; other agents read `AGENTS.md`
directly. Don't copy these rules into other files; point to this one.

Background: [README.md](README.md) (what rolane does and how to build it),
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) (current behaviour),
[docs/DECISIONS.md](docs/DECISIONS.md) (decision ledger) and
[docs/DISTRIBUTION.md](docs/DISTRIBUTION.md) (releases and website). Read the relevant
decisions before changing behaviour.

When instructions conflict, the maintainer's instruction in the current task wins, then
this file, then [docs/DECISIONS.md](docs/DECISIONS.md) and the documents it links, then
the patterns in existing code.

## Task modes and scope

- **Implement or fix:** follow the full workflow below (design, test-first, verify, stop
  for approval).
- **Review:** read-only unless asked to edit. Check claims against the code and by
  running tests rather than speculating.
- **Question or explain:** read-only; make no edits.
- **Docs-only:** edit documentation only; skip builds and tests.
- **Scope control:** touch only what the task requires. Don't reformat untouched files
  or refactor nearby code; note pre-existing issues in your summary. Ask before adding
  dependencies, changing the command-line surface or output format others may depend on,
  or changing behaviour not covered by DECISIONS.md or ARCHITECTURE.md.
- **Ambiguity:** stop and ask when instructions conflict, scope is unclear, or a change
  alters user-visible behaviour not settled in those documents. For minor choices within the
  design, pick the plain option and state the assumption in your handoff.

## How to write code

1. **Interface first, then tests, then implementation.** Define types and signatures
   with minimal compiling stubs, write real tests that assert the intended behaviour and
   watch them fail because the implementation is missing, then implement until they
   pass. Never use `todo!()`, `unimplemented!()` or a placeholder assertion to
   manufacture a failing test. This is the order of work, not of commits: never commit a
   stub that pretends to work.
2. **Bugs: one commit each.** Failing test, fix, verify, own commit.
3. **Plan before big work.** For multi-part work, write a plan with priorities, get it
   reviewed, then implement. Order commits so each leaves something the maintainer can
   run.
4. **Prove it on real input.** Unit tests are not enough for forge behaviour: run the
   built binary against a real repository (dry-run first) before calling a feature done.

## Code design

These rules apply to code you write or change; don't refactor unrelated code to satisfy
them. Where rules conflict, the earlier one wins.

1. **Correct and readable before clever.**
2. **Names say what things mean.** No `Manager`, `Helper`, `Util`, `Data`, `Info`.
   Booleans read as facts.
3. **One responsibility per module and function.** Decide or do the detail, not both.
4. **Dependencies point inward.** Pure logic (diff parsing, guardrails, fallback
   classification, formatting) takes values and traits and does no I/O. The network,
   keyring, filesystem and process calls sit at the edge behind small traits owned by the
   inner side, with in-memory test doubles.
5. **No speculative abstraction.** Add a trait or generic only for a second
   implementation or a test double needed now.
6. **No hidden effects.** A function answers a question or changes state, not both.
7. **Errors are explicit.** Propagate with context; no `unwrap`/`expect`/`panic!` for
   conditions that can happen at runtime (tests excepted). Never turn an error into a
   default silently. Auth, keyring and network failures must fail loudly (D11).
8. **Small, honest interfaces.** Keep implementation helpers private; expose only the
   module interfaces needed by callers and tests in `src/lib.rs` (`publish = false`).
   No boolean parameter that switches a function between two behaviours.
9. **Tests are code too.** One behaviour per test, named for it; fast, independent,
   repeatable; no wall-clock sleeps, no network, nothing written outside temp dirs that
   the test removes. Follow D13: keep Rust tests and test doubles under `tests/`
   (`tests/cli.rs` for black-box CLI tests, `tests/suite/main.rs` for module suites) with
   zero `#[cfg(test)]` or `#[path]` test modules in `src/`. JavaScript tests may live beside
   their source modules, as the website Worker tests do.
10. **Every comment has a reason to exist.** Say why, not what. No commented-out code and
    no `TODO` without where it's tracked.
11. **Meaningful numbers have names.**

Before handing back a change, check its diff against this list.

## Secrets and security

- Never write a private key, token or `.pem` to disk, logs, test fixtures or output.
  Keys live only in the OS keyring (D6); tokens exist only in memory or in the child
  process environment of an allowlisted pass-through (D7).
- No generic exec or environment-dumping features.
- Tests use in-memory secret stores, never the real keyring or network.

## Code review

Severity scale, also used in `docs/reviews/<topic>.md` and fix plans:

- **P0 (Critical):** secret leakage, wrong-identity action, data loss, crash. Blocks.
- **P1 (High):** broken behaviour or missing error handling on a real path. Blocks.
- **P2 (Medium):** edge-case bug, missing test for non-trivial logic, clear rule
  violation in new code. Fix before closing the work.
- **P3 (Low):** clarity, naming, minor cleanup. Non-blocking.

Findings cite `file:line`, severity, what fails and a concrete fix, and separate
pre-existing issues from ones the diff introduced.

## Verifying

After implementing, run all of these before committing; CI runs them on Linux, macOS and
Windows:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

- Reuse successful results when the reviewed change is unchanged; a docs-only change
  needs no builds or tests.
- Don't keep tests that can't fail.
- Keep code portable: no Unix-only paths or APIs without a `cfg` and a Windows
  counterpart.
- **Honest reporting:** never claim a check passed unless you ran it after your final
  edit and saw it pass. State which checks were skipped and why.

## Commits

- **Commit only when the maintainer says "commit"; push only when they say "push".**
- **Stop after each logical change** and wait for approval before starting the next.
- Each commit is one logical change, builds, and passes every check. Aim for at most 250
  changed lines (tests and docs included, `Cargo.lock` excluded); 350 is the hard limit.
- Never commit failing or disabled tests.
- **Messages:** short imperative subject, plain text without emoji, then a body saying
  what changed and why.
- **Git safety:** work on `main` unless asked to use a branch. Never force-push, rewrite
  pushed history, or run destructive commands without explicit approval. Stage only your
  files (`git add <paths>`); never `git add -A` or `git commit -a`.
- **Releases:** tag only when the maintainer says so.
- **Handoff summary:** report (1) what changed and why, (2) exact checks run or skipped,
  (3) assumptions and deviations, (4) pre-existing issues noticed.

## Documentation

Each fact has one home; link to it instead of restating it.

| Kind of information | Authoritative home |
|---|---|
| What rolane does and how to use and build it | [README.md](README.md) |
| Current behaviour, contracts, modules, failure behaviour | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) |
| Settled and superseded choices (`D1`...) | [docs/DECISIONS.md](docs/DECISIONS.md) |
| Releases, install channels and website | [docs/DISTRIBUTION.md](docs/DISTRIBUTION.md) |
| Plans, scope, acceptance criteria, progress, deferrals | [GitHub issues](https://github.com/edudar-dev/rolane/issues) |
| Historical review fix lists (non-authoritative) | [docs/reviews/](docs/reviews/) |

- Update the home document in the same piece of work whenever code changes what it
  describes; add a ledger row for a new decision. Update [README.md](README.md) for
  user-facing changes.
- Plans are GitHub issues, not files. Review fix lists go in `docs/reviews/<topic>.md`.
  Don't create other side documents.
- **Public repository hygiene:** this repository is public. Never commit secrets, `.pem`
  files, personal email addresses, real app IDs or slugs, checkout paths or other
  machine-specific details in docs, fixtures or commits. Use generic examples such as
  `myname-reviewer`.
- **Style:** concise plain prose, no emoji, Markdown wrapped at about 90 characters, cite
  decisions by ID (for example `D3`).
