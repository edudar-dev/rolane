# Distribution

How rolane reaches its users (D14, D15). The release workflow, release archives and
installer scripts are implemented; see the [README](../README.md#installing) to install.
The [website](#website) is live at <https://rolane.edudar.dev>. Homebrew, npm and PyPI
publishing are built but [not yet enabled](#package-channels); their scope, order and
acceptance criteria are in [issue 56](https://github.com/edudar-dev/rolane/issues/56) and
its sub-issues.

## Releases and channels

- GitHub Releases is the source of truth. `packaging.toml` describes the package to the
  `edudar/cli-pack` actions, which write `SHA256SUMS.txt`, `release-meta.json`,
  `install.sh` and `install.ps1`, and feed the [package channels](#package-channels).
- A `v*` tag releases, and must match the version in `Cargo.toml`;
  `.github/workflows/release.yml` builds, packages and publishes. A `workflow_dispatch`
  run of it builds everything and publishes nothing. The crate stays `publish = false`:
  there is no crates.io package.
- A release holds one archive per target (`rolane-<version>-<target>`, with `LICENSE` and
  `README.md`), the files above and generated notes.
- Channels: installer scripts and release archives, plus the
  [package channels](#package-channels).
- CI builds the `linux-x64` release binary on every pull request and smoke tests it
  against `packaging.toml`, running it from a staged npm package and wheel and installing
  it with a generated `install.sh`.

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

## Package channels

After creating the GitHub release, `release.yml` runs one job per package channel, which
publishes from that release's archives. A job runs only when its repository variable is
`true`. None is set yet, so nothing is published and neither the README nor the website
offers these channels.

| Channel | Publishes | Enabled by | Credential |
|---|---|---|---|
| Homebrew | `Formula/rolane.rb` in `edudar-dev/homebrew-rolane`, for macOS and Linux | `PUBLISH_HOMEBREW` | secret `HOMEBREW_TAP_TOKEN` |
| npm | `@edudar.dev/rolane`, a launcher, and one package per target | `PUBLISH_NPM` | trusted publishing |
| PyPI | `rolane`, one wheel per target | `PUBLISH_PYPI` | trusted publishing |

The npm launcher starts the binary as `rolane`, so a `gh-<role>` or `rolane-<role>`
symlink to it does not select a role (D1).

### First publish

The maintainer publishes each channel once by hand from `v0.1.0`, then enables its job for
later tags. Run these from a checkout of `main`: the binaries come from the release, and
`packaging.toml` and the packaged documents from the checkout.

Homebrew. Create the tap, look at the formula, publish it and try it:

```bash
gh repo create edudar-dev/homebrew-rolane --public --add-readme
cli_pack=git+https://github.com/edudar-dev/cli-pack@v1
uvx --from "$cli_pack" cli-pack publish --from-release v0.1.0 --only homebrew --dry-run
uvx --from "$cli_pack" cli-pack publish --from-release v0.1.0 --only homebrew
brew install edudar-dev/rolane/rolane && rolane --version
```

Then create a fine-grained token with write access to the contents of the tap only, and
enable the job:

```bash
gh secret set HOMEBREW_TAP_TOKEN --repo edudar-dev/rolane
gh variable set PUBLISH_HOMEBREW --body true --repo edudar-dev/rolane
```

npm. Sign in, look at what would be published, publish it (add `--otp <code>` to the second
command if npm asks for one) and try it:

```bash
npm login
cli_pack=git+https://github.com/edudar-dev/cli-pack@v1
uvx --from "$cli_pack" cli-pack publish-npm --from-release v0.1.0 --dry-run
uvx --from "$cli_pack" cli-pack publish-npm --from-release v0.1.0
npm install --global @edudar.dev/rolane && rolane --version
```

A publish that stops part way cannot simply be run again, because npm rejects a version
that already exists. Then trust the release workflow on each of the six packages (npm
11.10 or newer) and enable the job:

```bash
for target in "" -darwin-arm64 -darwin-x64 -linux-arm64 -linux-x64 -win32-x64; do
  npm trust github "@edudar.dev/rolane$target" --repo edudar-dev/rolane \
    --file release.yml --allow-publish
done
gh variable set PUBLISH_NPM --body true --repo edudar-dev/rolane
```

PyPI. Build the wheels, check them and upload them. `twine` asks for an API token; the
first upload of a new project needs an account-wide one, to be deleted afterwards:

```bash
cli_pack=git+https://github.com/edudar-dev/cli-pack@v1
wheels=$(mktemp -d)
uvx --from "$cli_pack" cli-pack publish-pypi --from-release v0.1.0 --build-only "$wheels"
uvx twine check "$wheels"/*
uvx twine upload "$wheels"/*
uv tool install rolane && rolane --version
```

Then, in the project's publishing settings on PyPI, add a GitHub trusted publisher (owner
`edudar-dev`, repository `rolane`, workflow `release.yml`, no environment) and enable the
job:

```bash
gh variable set PUBLISH_PYPI --body true --repo edudar-dev/rolane
```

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
