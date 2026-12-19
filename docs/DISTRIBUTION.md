# Distribution

How rolane reaches its users (D14, D15). The release workflow, release archives and
installer scripts are implemented; see the [README](../README.md#installing) to install.
The [website](#website) is live at <https://rolane.edudar.dev>. The
[package channels](#package-channels), Homebrew, npm and PyPI, carry `0.1.0`, and the
README gives their commands. Their scope, order and acceptance criteria are in
[issue 56](https://github.com/edudar-dev/rolane/issues/56) and its sub-issues.

## Releases and channels

- GitHub Releases is the source of truth. `packaging.toml` describes the package to the
  `edudar/cli-pack` actions, which write `SHA256SUMS.txt`, `release-meta.json`,
  `install.sh` and `install.ps1`, and feed the [package channels](#package-channels).
- A `v*` tag releases, and must match the version in `Cargo.toml`;
  `.github/workflows/release.yml` builds, packages and publishes. A `workflow_dispatch`
  run of it with no `release_tag` builds everything and publishes nothing; with one it
  [publishes an existing release](#publishing-an-existing-release). The crate stays
  `publish = false`: there is no crates.io package.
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
publishes from that release's archives. A channel publishes only when its repository
variable is `true`, and all three are, so the next `v*` tag publishes to every channel.
`0.1.0` went to Homebrew and npm by hand and to PyPI by a manual run of `release.yml`.

| Channel | Publishes | Enabled by | Credential |
|---|---|---|---|
| Homebrew | `Formula/rolane.rb` in `edudar-dev/homebrew-rolane`, for macOS and Linux | `PUBLISH_HOMEBREW` | secret `HOMEBREW_TAP_TOKEN` |
| npm | `@edudar.dev/rolane`, a launcher, and one package per target | `PUBLISH_NPM` | trusted publishing |
| PyPI | `rolane`, one wheel per target | `PUBLISH_PYPI` | trusted publishing |

The npm launcher starts the binary as `rolane`, so a `gh-<role>` or `rolane-<role>`
symlink to it does not select a role (D1).

### Publishing an existing release

A manual run that names a `release_tag` publishes that release to one channel. It builds
nothing and neither creates nor edits the GitHub release. The binaries come from the
release; the workflow, `packaging.toml` and the packaged documents come from the ref it
runs on.

| Input | Default | Meaning |
|---|---|---|
| `release_tag` | empty | A published release tagged like `v1.2.3`; empty only builds |
| `channel` | `pypi` | `npm`, `pypi` or `homebrew` |
| `dry_run` | `true` | Stage the packages and upload nothing |

`.github/scripts/validate_release.py` checks the request before the channel job starts:

- Drafts and prereleases are refused.
- A real publish needs the channel's variable to be `true`, so one switch covers tags and
  manual runs. A dry run ignores it.
- A real Homebrew publish takes only the latest release, because the tap holds a single
  formula. npm and PyPI refuse to replace a published file, and npm refuses to move
  `latest` back to an older version.

A dry run does not sign in to anything, so it does not prove a channel's credential:

```bash
gh workflow run release.yml --repo edudar-dev/rolane --ref main \
  -f release_tag=v0.1.0 -f channel=pypi -f dry_run=true
```

A publish that stops part way cannot simply be run again, because npm rejects a version
that already exists.

### Setting up a channel

PyPI. The project `rolane` trusts `release.yml` of `edudar-dev/rolane`, with no
environment, so uploads need no token. It was created through a pending trusted publisher,
which PyPI takes before a project's first upload.

Homebrew. The channel is enabled: the tap exists, `PUBLISH_HOMEBREW` is `true` and the
secret `HOMEBREW_TAP_TOKEN` is set. The token must be fine-grained, with write access to
the contents of the tap only. To replace it:

```bash
gh secret set HOMEBREW_TAP_TOKEN --repo edudar-dev/rolane
```

npm. The six packages trust `release.yml` of `edudar-dev/rolane`. A package for a new
target is first published by hand and then trusted the same way (npm 11.10 or newer):

```bash
npm trust github "@edudar.dev/rolane-<target>" --repo edudar-dev/rolane \
  --file release.yml --allow-publish
```

## Website

- One zero-dependency Worker, `rolane-site`, serves `rolane.edudar.dev`. Its entry point
  is `site/worker.js`. The Worker renders the page per request using static page content.
- `/` and `/index.html` serve the same page. The header links to the latest published
  release using a validated GitHub redirect cached for five minutes. If the two-second
  lookup fails, the page omits the link. Mobile navigation uses labelled icons.
  Selecting a v0.1 preset changes the bot in
  the illustrated headline, example, badge, permissions and setup command together.
  Both pickers use native radio buttons and CSS. An inline script draws the desktop
  side gutters as circuit artwork, adapting to row geometry with `ResizeObserver` and
  animating pulses with the Web Animations API. Reduced motion keeps the artwork still.
  Without JavaScript, navigation, content, pickers and the illustrated banner remain
  available, with no side-gutter traces. The page loads no external resources. Add a
  channel only when its command works.
- `/install.sh` and `/install.ps1` proxy the latest release's assets, cached for five
  minutes, and name the served tag in `x-rolane-release`. The tag comes from GitHub's
  redirect for a latest download, not from the REST API, whose anonymous hourly limit
  Workers share. When that fails, the release pinned in `PINNED_TAG` is served, and `502`
  when it cannot be fetched either.
- Other paths return 404.
- `node --test site/worker.test.mjs` checks the routes and artwork; CI and the Cloudflare
  build run it.

### Reusing the page

Copy `site/edition.js` and `site/circuits.js` together. Call `edition()` with the product's
name, icon SVG, OKLCH hue, links, section index, content rows and footer. Each row takes
one or two sections. The index links to IDs on rows or sections. Use only trusted markup
from the site source. The renderer interpolates it directly into the page. An optional
`spread` supplies decorative artwork and a headline between the masthead and index.

The shared modules handle light and dark themes, responsive columns and circuit artwork.
The rolane entry point supplies hue 320°, installation and platform instructions.
`site/landscape.js` supplies the illustrated headline. `site/roles.js` supplies the bot,
diagram and role guide. Its `PRESETS` list drives both the controls and the content.
`site/gutters.js` supplies the decorative side gutters via the optional `gutters` and
`script` slots of `edition()`. Include `gutters.markup`, `gutters.script` and append
`gutters.styles` to the supplied `styles`. Likewise include `landscapeStyles` with the
illustrated spread and the role guide styles with the role guide. An app can supply its
own artwork and sections and omit these modules and optional slots.

### Deploying

Deployment is by hand through the Cloudflare API, so no Cloudflare token is stored in
GitHub, and the maintainer approves each one. The token needs Zone Read, DNS Edit and
Workers Scripts Edit. Set `PINNED_TAG` to the latest release before deploying.

1. Look up the account and the ID of zone `edudar.dev`. Before the first deploy,
   `GET /zones/{zone_id}/dns_records?name=rolane.edudar.dev` must return no record.
2. `PUT /accounts/{account_id}/workers/scripts/rolane-site` as `multipart/form-data`.
   Use `{"main_module":"worker.js","compatibility_date":"2026-01-01"}` for the
   [metadata part](https://developers.cloudflare.com/workers/configuration/multipart-upload-metadata/).
   Upload all JavaScript modules from `site/` in that request, each with its filename
   and type `application/javascript+module`.
3. First deploy only: `PUT /accounts/{account_id}/workers/domains` with
   `{"hostname":"rolane.edudar.dev","service":"rolane-site","zone_id":"{zone_id}"}`.
   Cloudflare creates the DNS record and certificate.
4. Check with `curl` that `/`, `/install.sh` and `/install.ps1` answer 200 and an unknown
   path 404, and that every install command on the page works as written.
5. First deploy only: set the repository's homepage to `https://rolane.edudar.dev`.
