# Distribution

How rolane reaches its users (D14, D15). The release workflow, release archives and
installer scripts are implemented; see the [README](../README.md#installing) to install.
Homebrew, npm, PyPI and the website are not implemented yet. Their scope, order and
acceptance criteria are in [issue 56](https://github.com/edudar-dev/rolane/issues/56) and
its sub-issues.

## Releases and channels

- GitHub Releases is the source of truth. `packaging.toml` describes the package to the
  `edudar/cli-pack` actions, which write `SHA256SUMS.txt`, `release-meta.json`,
  `install.sh` and `install.ps1`, and will feed every other channel.
- A `v*` tag releases, and must match the version in `Cargo.toml`;
  `.github/workflows/release.yml` builds, packages and publishes. A `workflow_dispatch`
  run of it builds everything and publishes nothing. The crate stays `publish = false`:
  there is no crates.io package.
- A release holds one archive per target (`rolane-<version>-<target>`, with `LICENSE` and
  `README.md`), the files above and generated notes.
- Channels: installer scripts and release archives. Planned: Homebrew
  (`edudar/homebrew-rolane`), npm (`@edudar.dev/rolane`) and PyPI (`rolane`).
- CI builds the `linux-x64` release binary on every pull request and smoke tests it
  against `packaging.toml`, installing it with a generated `install.sh`.

| Target | Build |
|---|---|
| `macos-arm64` | native |
| `macos-x64` | cross from arm64 |
| `linux-x64`, `linux-arm64` | native, static musl |
| `windows-x64` | native, static C runtime |

- Static musl avoids a glibc floor, so one binary runs on old distributions and in
  containers. `packaging.toml` requires it, so packaging fails on a dynamically linked
  Linux binary.
- The Windows binary does not need the Visual C++ redistributable.
- macOS binaries are not signed or notarized in 0.1, so an upgraded binary needs
  Keychain access approved again (D6).
- Installers do not create the `rolane-<role>` or `gh-<role>` symlinks (D1).

## Website

- One zero-dependency ES-module Worker, `rolane-site`, on the custom domain
  `rolane.edudar.dev`, with its source in `site/worker.js`.
- `/` is a landing page that shows only the channels that are live, in light and dark
  following the system theme.
- `/install.sh` and `/install.ps1` proxy the latest release's assets, with a pinned tag
  as fallback. Other paths return 404.
- Deployed by hand through the Cloudflare API, so no Cloudflare token is stored in
  GitHub.
