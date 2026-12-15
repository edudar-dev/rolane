# Distribution

How rolane reaches its users (D14, D15). Today it is only built from source; see the
[README](../README.md#build-and-test). Releases, install channels and the website are
not implemented yet. Their scope, order and acceptance criteria are in
[issue 56](https://github.com/edudar-dev/rolane/issues/56) and its sub-issues.

## Releases and channels

- GitHub Releases is the source of truth. `packaging.toml` with the `edudar/cli-pack`
  actions produces checksums and installers and feeds every other channel.
- A `v*` tag releases, and must match the version in `Cargo.toml`. The crate stays
  `publish = false`: there is no crates.io package.
- Channels: installer scripts, release archives, Homebrew (`edudar/homebrew-rolane`),
  npm (`@edudar.dev/rolane`) and PyPI (`rolane`).

| Target | Build |
|---|---|
| `macos-arm64` | native |
| `macos-x64` | cross from arm64 |
| `linux-x64`, `linux-arm64` | native, static musl |
| `windows-x64` | native |

- Static musl avoids a glibc floor, so one binary runs on old distributions and in
  containers. If `aws-lc-sys` cannot be built for musl, Linux builds use glibc and
  `packaging.toml` declares the floor.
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
