// The rolane.edudar.dev Worker (D15). Deployed by hand: see docs/DISTRIBUTION.md.

import { edition } from "./edition.js";
import { gutters } from "./gutters.js";
import { landscape, landscapeStyles } from "./landscape.js";
import { roleGuide } from "./roles.js";

const RELEASES = "https://github.com/edudar-dev/rolane/releases";
// Served when the latest release cannot be fetched, so it has to be a published one.
const PINNED_TAG = "v0.3.0";
const CACHE_SECONDS = 300;
const RELEASE_LOOKUP_TIMEOUT_MS = 2000;
const INSTALLER_PATHS = new Set(["/install.sh", "/install.ps1"]);
const EDGE_CACHE = { cf: { cacheTtl: CACHE_SECONDS, cacheEverything: true } };
const TAG_IN_DOWNLOAD_URL = /\/releases\/download\/(v\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\//;
const PAGE_PATHS = new Set(["/", "/index.html"]);

// Inline assets/icons/rolane.svg for the favicon and the masthead.
const ROLANE_ICON = `<svg class="icon" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" aria-hidden="true">
<rect width="64" height="64" rx="10" fill="#2B1A2F" />
<rect x="12" y="0" width="6" height="64" fill="#413145" />
<rect x="12" y="14" width="6" height="14" fill="#C697D0" />
<rect x="12" y="36" width="6" height="14" fill="#C697D0" />
<rect x="24" y="17" width="8" height="8" fill="#EFE9F0" />
<rect x="36" y="17" width="16" height="8" fill="#EFE9F0" />
<rect x="24" y="39" width="8" height="8" fill="#EFE9F0" />
<rect x="36" y="39" width="16" height="8" fill="#EFE9F0" />
</svg>`;

const PLATFORM_STYLES = `
#platforms { grid-template-columns: 1fr 1.9fr; }
#platforms h2 { font-size: 1.55rem; }
#platforms h3 { margin: 0 0 .2rem; font-weight: 650; }
#platforms p, #platforms li, #platforms h3 { font-size: .93rem; }
`;

const guide = roleGuide();
const PAGE_CONTENT = {
  name: "rolane",
  hue: 320,
  icon: ROLANE_ICON,
  tagline: "Role identities for coding agents",
  description: "A CLI that gives coding agents a separate identity and scoped permissions for each role.",
  spread: landscape(guide.landscapeBot),
  gutters: gutters.markup,
  script: gutters.script,
  styles: guide.styles + landscapeStyles + PLATFORM_STYLES + gutters.styles,
  links: `
<a href="https://github.com/edudar-dev/rolane#readme" aria-label="Docs" title="Docs">
<svg class="mobile-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true"><path d="M12 6C9 4 5 4 2 5v14c3-1 7-1 10 1 3-2 7-2 10-1V5c-3-1-7-1-10 1v14"/></svg><span>Docs</span></a>
<a href="https://github.com/edudar-dev/rolane/releases" aria-label="Releases" title="Releases">
<svg class="mobile-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true"><path d="M3 3h9l9 9a2 2 0 0 1 0 2.8L14.8 21a2 2 0 0 1-2.8 0l-9-9z M8 7a1 1 0 1 0 0 2 1 1 0 1 0 0-2"/></svg><span>Releases</span></a>
<a href="https://github.com/edudar-dev/rolane" aria-label="GitHub" title="GitHub">
<svg width="19" height="19" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
<path d="M12 0a12 12 0 0 0-3.8 23.4c.6.1.8-.3.8-.6v-2.3c-3.34.72-4.04-1.42-4.04-1.42-.55-1.39-1.34-1.76-1.34-1.76-1.09-.74.08-.73.08-.73 1.21.08 1.84 1.24 1.84 1.24 1.07 1.83 2.81 1.3 3.5.99.1-.78.41-1.31.76-1.61-2.67-.3-5.47-1.33-5.47-5.93 0-1.31.47-2.38 1.24-3.22-.12-.3-.54-1.52.12-3.18 0 0 1.01-.32 3.3 1.23a11.5 11.5 0 0 1 6.01 0c2.29-1.55 3.3-1.23 3.3-1.23.66 1.66.24 2.88.12 3.18a4.63 4.63 0 0 1 1.24 3.22c0 4.61-2.81 5.62-5.48 5.92.43.37.81 1.1.81 2.22v3.38c0 .32.22.71.83.59A12 12 0 0 0 12 0Z"/>
</svg><span>GitHub</span></a>`,
  index: [
    ["how", "How it works"], ["presets", "Presets"], ["install", "Install"],
    ["quick-start", "Quick start"], ["platforms", "Platforms"],
  ],
  rows: [
    { content: guide.overview },
    { content: `
<section id="install">
<h2>Install</h2>
<div class="methods" role="group" aria-label="Installation method">
<input type="radio" name="method" id="scripts" checked><label for="scripts">Scripts</label>
<div>
<h3>macOS and Linux</h3>
<pre><code>curl -fsSL https://rolane.edudar.dev/install.sh | sh</code></pre>
<h3>Windows (PowerShell)</h3>
<pre><code>irm https://rolane.edudar.dev/install.ps1 | iex</code></pre>
<details>
<summary>Install locations and verification</summary>
<p>The installers check the download against the release's <code>SHA256SUMS.txt</code>.
<code>install.sh</code> installs to <code>~/.local/bin</code> and says so if that is not on
your <code>PATH</code>; <code>install.ps1</code> installs to
<code>%LOCALAPPDATA%\\rolane\\bin</code> and adds it to your user <code>PATH</code>. Set
<code>ROLANE_INSTALL_DIR</code> to install elsewhere.</p>
</details>
</div>
<input type="radio" name="method" id="homebrew"><label for="homebrew">Homebrew</label>
<div>
<h3>Homebrew (macOS and Linux)</h3>
<pre><code>brew install edudar-dev/rolane/rolane</code></pre>
<p>The formula comes from rolane's own tap, so Homebrew may ask you to confirm that it
should trust it.</p>
</div>
<input type="radio" name="method" id="npm"><label for="npm">npm</label>
<div>
<h3>npm (all supported targets)</h3>
<pre><code>npm install --global @edudar.dev/rolane</code></pre>
<p>Needs Node.js 18 or newer.</p>
</div>
<input type="radio" name="method" id="uv"><label for="uv">uv</label>
<div>
<h3>uv, from PyPI (all supported targets)</h3>
<pre><code>uv tool install rolane</code></pre>
</div>
<input type="radio" name="method" id="archive"><label for="archive">Archive</label>
<div>
<h3>Release archive</h3>
<p>Download the archive for your platform and <code>SHA256SUMS.txt</code> from the
<a href="https://github.com/edudar-dev/rolane/releases/latest">latest release</a> into one
folder, run the check below there, unpack the archive and put <code>rolane</code> on your
<code>PATH</code>.</p>
<h3>Check on Linux (GNU coreutils)</h3>
<pre><code>sha256sum --ignore-missing -c SHA256SUMS.txt</code></pre>
<h3>Check on macOS</h3>
<pre><code>shasum -a 256 --ignore-missing -c SHA256SUMS.txt</code></pre>
</div>
</div>
</section>
<section id="quick-start">
<h2>Quick start</h2>
<p>Create a GitHub App for the selected role. Your browser opens for confirmation, and the
private key goes into your OS keyring.</p>
${guide.setup}
<p>By default, the private app belongs to your personal account and starts with the name
<code>rolane-&lt;role&gt;</code>. A private app can only be installed on its owner’s account.</p>
<details>
<summary>Organization ownership and custom names</summary>
<p>Starting in v0.3.0, use <code>--org</code> with the organization login for organization
repositories. Use <code>--name</code> to choose the initial app name. You can use either
option independently. Run <code>rolane init --help</code> for details.</p>
<pre><code>rolane init reviewer --org example-team --name "Example Team Reviewer"</code></pre>
</details>
<p>Confirm the app on GitHub, then choose the repositories where it can act.</p>
<p>In a local clone of a repository where you installed the app, check that rolane can get
a token.</p>
<pre><code>rolane status</code></pre>
<p>Run <code>rolane --help</code> for all commands. To use <code>gh</code> as a role,
install the <a href="https://cli.github.com/">GitHub CLI</a>.</p>
</section>` },
    { id: "platforms", content: `
<section>
<h2>Supported targets</h2>
<ul>
<li><code>macos-arm64</code> and <code>macos-x64</code></li>
<li><code>linux-x64</code> and <code>linux-arm64</code>, statically linked</li>
<li><code>windows-x64</code></li>
</ul>
</section>

<section>
<h2>Platform notes</h2>
<h3>macOS</h3>
<p>Keychain access is approved per binary, so after an upgrade run <code>rolane status</code>
and allow it again. The binaries are not signed or notarized: if a browser downloaded the
archive and Gatekeeper blocks <code>rolane</code>, run
<code>xattr -d com.apple.quarantine rolane</code>.</p>
<h3>Linux</h3>
<p>Private keys are kept through the Secret Service API, so a provider such as GNOME Keyring
must be running and unlocked. Headless servers and containers often have none, and commands
that need a key fail there.</p>
</section>` },
  ],
  footer: 'MIT license. <a href="https://github.com/edudar-dev/rolane">edudar-dev/rolane</a>',
};

export default {
  /**
   * Serves the landing page and the installers of the latest GitHub release; any other
   * path is 404.
   * @param {Request} request
   * @returns {Promise<Response>}
   */
  async fetch(request) {
    const { pathname } = new URL(request.url);
    if (PAGE_PATHS.has(pathname)) return pageResponse();
    if (INSTALLER_PATHS.has(pathname)) return installer(pathname.slice(1));
    return textResponse(404, "Not Found\n");
  },
};

async function pageResponse() {
  const tag = await latestPageTag();
  const version = tag ? `<a class="version" href="${RELEASES}/tag/${tag}">${tag}</a>` : "";
  return new Response(edition({ ...PAGE_CONTENT, version }), {
    headers: {
      "content-type": "text/html; charset=utf-8",
      "cache-control": `public, max-age=${CACHE_SECONDS}`,
    },
  });
}

// Return the validated latest release tag, or an empty string if unavailable.
async function latestPageTag() {
  try {
    const response = await fetch(`${RELEASES}/latest`, {
      ...EDGE_CACHE, redirect: "manual", signal: AbortSignal.timeout(RELEASE_LOOKUP_TIMEOUT_MS),
    });
    const location = response.headers.get("location") ?? "";
    const prefix = `${RELEASES}/tag/`;
    const tag = location.slice(prefix.length);
    if (response.status >= 300 && response.status < 400 && location.startsWith(prefix) &&
        /^v\d+\.\d+\.\d+(?:-[A-Za-z0-9.-]+)?$/.test(tag)) return tag;
    console.warn(`no valid latest release redirect: HTTP ${response.status}`);
  } catch (error) {
    console.warn(`cannot look up latest release: ${error}`);
  }
  return "";
}

async function installer(file) {
  const latest = await latestTag(file);
  for (const tag of new Set([latest ?? PINNED_TAG, PINNED_TAG])) {
    const script = await releaseAsset(tag, file);
    if (script !== null) {
      return textResponse(200, script, {
        "cache-control": `public, max-age=${CACHE_SECONDS}`,
        "x-rolane-release": tag,
      });
    }
  }
  // An error status makes `curl -f` stop, so nothing is piped into a shell.
  return textResponse(502, "The installer could not be fetched from GitHub.\n", {
    "cache-control": "no-store",
  });
}

// GitHub redirects a "latest" download to a URL that names the tag. Unlike asking the
// REST API, this does not count against its hourly limit for anonymous requests, which
// Workers would share with everyone else on the same outgoing address.
async function latestTag(file) {
  const url = `${RELEASES}/latest/download/${file}`;
  try {
    const response = await fetch(url, { ...EDGE_CACHE, redirect: "manual" });
    const tag = response.headers.get("location")?.match(TAG_IN_DOWNLOAD_URL)?.[1];
    if (tag) return tag;
    console.warn(`no release tag from ${url}: HTTP ${response.status}`);
  } catch (error) {
    console.warn(`cannot reach ${url}: ${error}`);
  }
  return null;
}

async function releaseAsset(tag, file) {
  const url = `${RELEASES}/download/${tag}/${file}`;
  try {
    const response = await fetch(url, EDGE_CACHE);
    if (response.ok) return await response.text();
    console.warn(`cannot fetch ${url}: HTTP ${response.status}`);
  } catch (error) {
    console.warn(`cannot reach ${url}: ${error}`);
  }
  return null;
}

function textResponse(status, body, headers = {}) {
  return new Response(body, {
    status,
    headers: { "content-type": "text/plain; charset=utf-8", ...headers },
  });
}
