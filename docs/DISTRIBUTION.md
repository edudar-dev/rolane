# Distribution

How rolane reaches its users (D14, D15). The release workflow, release archives and
installer scripts are implemented; see the [README](../README.md#installing) to install.
The [website](#website) is live at <https://rolane.edudar.dev>. Homebrew, npm and PyPI are
not implemented yet; their scope, order and acceptance criteria are in
[issue 56](https://github.com/edudar-dev/rolane/issues/56) and its sub-issues.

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
- `/` and `/index.html` are a landing page in light and dark that follows the system theme.
  It shows only the channels that are live: add a channel's command once it works, then
  redeploy. Colours and icons (from `assets/icons/`) are inline, so it requests nothing
  from another origin.
- `/install.sh` and `/install.ps1` proxy the latest release's assets, cached for five
  minutes, and name the served tag in `x-rolane-release`. The tag comes from GitHub's
  redirect for a latest download, not from the REST API, whose anonymous hourly limit
  Workers share. When that fails, the release pinned in `PINNED_TAG` is served, and `502`
  when it cannot be fetched either.
- Other paths return 404.
- `node --test tests/site/worker.test.mjs` checks the routes; CI runs it.

### Deploying

Deployment is by hand through the Cloudflare API, so no Cloudflare token is stored in
GitHub, and the maintainer approves each one. The token needs Zone Read, DNS Edit and
Workers Scripts Edit. Set `PINNED_TAG` to the latest release before deploying.

1. Look up the account and the ID of zone `edudar.dev`. Before the first deploy,
   `GET /zones/{zone_id}/dns_records?name=rolane.edudar.dev` must return no record.
2. `PUT /accounts/{account_id}/workers/scripts/rolane-site` as `multipart/form-data`: a
   `metadata` part, `{"main_module":"worker.js","compatibility_date":"2026-01-01"}`, and a
   `worker.js` part of type `application/javascript+module`.
3. First deploy only: `PUT /accounts/{account_id}/workers/domains` with
   `{"hostname":"rolane.edudar.dev","service":"rolane-site","zone_id":"{zone_id}"}`.
   Cloudflare creates the DNS record and certificate.
4. Check with `curl` that `/`, `/install.sh` and `/install.ps1` answer 200 and an unknown
   path 404, and that every install command on the page works as written.
5. First deploy only: set the repository's homepage to `https://rolane.edudar.dev`.
