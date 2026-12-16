// The rolane.edudar.dev Worker (D15). Deployed by hand: see docs/DISTRIBUTION.md.

const RELEASES = "https://github.com/edudar-dev/rolane/releases";
// Served when the latest release cannot be fetched, so it has to be a published one.
const PINNED_TAG = "v0.1.0";
const CACHE_SECONDS = 300;
const INSTALLER_PATHS = new Set(["/install.sh", "/install.ps1"]);
const EDGE_CACHE = { cf: { cacheTtl: CACHE_SECONDS, cacheEverything: true } };
const TAG_IN_DOWNLOAD_URL = /\/releases\/download\/(v\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\//;
const PAGE_PATHS = new Set(["/", "/index.html"]);

// The shapes of the icons in assets/icons, inline so that the page needs no other file.
const ROLANE_ICON = `
<rect width="64" height="64" rx="10" fill="#2B1A2F" />
<rect x="12" y="0" width="6" height="64" fill="#413145" />
<rect x="12" y="14" width="6" height="14" fill="#C697D0" />
<rect x="12" y="36" width="6" height="14" fill="#C697D0" />
<rect x="24" y="17" width="8" height="8" fill="#EFE9F0" />
<rect x="36" y="17" width="16" height="8" fill="#EFE9F0" />
<rect x="24" y="39" width="8" height="8" fill="#EFE9F0" />
<rect x="36" y="39" width="16" height="8" fill="#EFE9F0" />`;
const IMPLEMENTER_ICON = `
<rect width="64" height="64" rx="10" fill="#2B1A2F" />
<rect x="12" y="0" width="6" height="64" fill="#413145" />
<rect x="12" y="14" width="6" height="34" fill="#DB92AE" />
<path d="M33 19 L46 32 L33 45" fill="none" stroke="#DB92AE" stroke-width="6" stroke-linecap="butt" stroke-linejoin="miter" />`;
const REVIEWER_ICON = `
<rect width="64" height="64" rx="10" fill="#2B1A2F" />
<rect x="12" y="0" width="6" height="64" fill="#413145" />
<rect x="12" y="16" width="6" height="34" fill="#AAA1E3" />
<path d="M26 33 L35 42 L51 26" fill="none" stroke="#AAA1E3" stroke-width="6" stroke-linecap="butt" stroke-linejoin="miter" />`;

function iconSvg(shapes) {
  return `<svg class="icon" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" aria-hidden="true">${shapes}</svg>`;
}

const PAGE = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>rolane: role identities for coding agents</title>
<meta name="description" content="A command-line tool that gives coding agents their own reviewer and implementer identities on GitHub, instead of your credentials.">
<link rel="icon" href="data:image/svg+xml,${encodeURIComponent(iconSvg(ROLANE_ICON))}">
<style>
:root {
  color-scheme: light dark;
  --page: oklch(97.5% 0.010 320);
  --surface: oklch(100% 0 320);
  --code: oklch(94% 0.014 320);
  --border: oklch(87% 0.016 320);
  --text: oklch(22% 0.020 320);
  --muted: oklch(48% 0.020 320);
  --link: oklch(45% 0.115 320);
  --tile-rim: transparent;
}
@media (prefers-color-scheme: dark) {
  :root {
    --page: oklch(15% 0.014 320);
    --surface: oklch(20% 0.016 320);
    --code: oklch(12% 0.012 320);
    --border: oklch(29% 0.020 320);
    --text: oklch(93% 0.010 320);
    --muted: oklch(68% 0.018 320);
    --link: oklch(76% 0.095 320);
    --tile-rim: oklch(100% 0 0 / 0.14);
  }
}
* { box-sizing: border-box; }
body { margin: 0; background: var(--page); color: var(--text); line-height: 1.6;
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif; }
main { max-width: 780px; margin: 0 auto; padding: 2.5rem 1rem 3rem; }
a { color: var(--link); }
header { display: flex; align-items: center; gap: 1rem; }
h1 { margin: 0; font-size: 2.4rem; line-height: 1.1; }
header p { margin: 0.25rem 0 0; color: var(--muted); }
h2 { margin: 0 0 0.75rem; font-size: 1.15rem; }
h3 { margin: 1rem 0 0.35rem; font-size: 0.95rem; }
nav { display: flex; flex-wrap: wrap; gap: 1.25rem; margin-bottom: 1.5rem; font-weight: 600; }
section { background: var(--surface); border: 1px solid var(--border); border-radius: 12px;
  padding: 1.15rem; margin-bottom: 1rem; }
section > :last-child, section > div > :last-child { margin-bottom: 0; }
pre, code { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
code { font-size: 0.88em; overflow-wrap: anywhere; }
pre { margin: 0; padding: 0.8rem 0.9rem; background: var(--code); border: 1px solid var(--border);
  border-radius: 8px; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 0.84rem; }
pre code { font-size: inherit; }
ul { margin: 0; padding-left: 1.2rem; }
.icon { display: block; flex: none; width: 2.5rem; height: 2.5rem; border-radius: 15.625%;
  box-shadow: 0 0 0 1px var(--tile-rim); }
header .icon { width: 4rem; height: 4rem; }
.role { display: flex; gap: 0.9rem; align-items: flex-start; margin-bottom: 1rem; }
.role h3 { margin: 0; }
.role p { margin: 0; }
footer { color: var(--muted); font-size: 0.85rem; }
/* Keeps an installer URL on one line on a phone. */
@media (max-width: 420px) {
  main { padding-inline: 0.75rem; }
  section { padding: 0.9rem; }
  pre { padding: 0.7rem 0.6rem; font-size: 0.77rem; }
}
</style>
</head>
<body>
<main>
<header>
${iconSvg(ROLANE_ICON)}
<div>
<h1>rolane</h1>
<p>Scoped role identities for coding agents</p>
</div>
</header>
<p>Instead of every agent sharing your personal credentials, each role acts as its own bot
account with only the permissions that role needs. rolane is a small command-line tool; in
version 0.1 a role is a GitHub App that you own.</p>
<nav>
<a href="https://github.com/edudar-dev/rolane">GitHub</a>
<a href="https://github.com/edudar-dev/rolane/releases">Releases</a>
<a href="https://github.com/edudar-dev/rolane#readme">Documentation</a>
</nav>

<section>
<h2>Roles</h2>
<div class="role">
${iconSvg(REVIEWER_ICON)}
<div>
<h3>reviewer</h3>
<p>Submits native reviews with inline comments and tracks the review threads it has
verified.</p>
</div>
</div>
<div class="role">
${iconSvg(IMPLEMENTER_ICON)}
<div>
<h3>implementer</h3>
<p>Opens pull requests, comments and replies to review threads.</p>
</div>
</div>
<p>With the default permissions neither bot can push to <code>main</code> or merge.</p>
</section>

<section>
<h2>Install</h2>
<h3>macOS and Linux</h3>
<pre><code>curl -fsSL https://rolane.edudar.dev/install.sh | sh</code></pre>
<h3>Windows (PowerShell)</h3>
<pre><code>irm https://rolane.edudar.dev/install.ps1 | iex</code></pre>
<p>The installers check the download against the release's <code>SHA256SUMS.txt</code>.
<code>install.sh</code> installs to <code>~/.local/bin</code> and says so if that is not on
your <code>PATH</code>; <code>install.ps1</code> installs to
<code>%LOCALAPPDATA%\\rolane\\bin</code> and adds it to your user <code>PATH</code>. Set
<code>ROLANE_INSTALL_DIR</code> to install elsewhere.</p>
<h3>Homebrew (macOS and Linux)</h3>
<pre><code>brew install edudar-dev/rolane/rolane</code></pre>
<p>The formula comes from rolane's own tap, so Homebrew may ask you to confirm that it
should trust it.</p>
<h3>npm (all supported targets)</h3>
<pre><code>npm install --global @edudar.dev/rolane</code></pre>
<p>Needs Node.js 18 or newer.</p>
<h3>uv, from PyPI (all supported targets)</h3>
<pre><code>uv tool install rolane</code></pre>
<h3>Release archive</h3>
<p>Or download the archive for your platform and <code>SHA256SUMS.txt</code> from the
<a href="https://github.com/edudar-dev/rolane/releases/latest">latest release</a> into one
folder, run the check below there, unpack the archive and put <code>rolane</code> on your
<code>PATH</code>.</p>
<h3>Check on Linux (GNU coreutils)</h3>
<pre><code>sha256sum --ignore-missing -c SHA256SUMS.txt</code></pre>
<h3>Check on macOS</h3>
<pre><code>shasum -a 256 --ignore-missing -c SHA256SUMS.txt</code></pre>
</section>

<section>
<h2>Quick start</h2>
<p>Create and install a GitHub App for each role. Your browser opens to confirm, and the
private key goes straight into the operating system's keyring.</p>
<pre><code>rolane init reviewer
rolane init implementer</code></pre>
<p>Then, in a clone of a repository where the apps are installed, check that each role can
get a token.</p>
<pre><code>rolane status</code></pre>
<p>Run <code>rolane --help</code> for every command. Commands that run <code>gh</code> as a
role need the <a href="https://cli.github.com/">GitHub CLI</a>.</p>
</section>

<section>
<h2>Supported targets</h2>
<ul>
<li><code>macos-arm64</code> (Apple silicon) and <code>macos-x64</code> (Intel)</li>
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
</section>

<footer>MIT license. <a href="https://github.com/edudar-dev/rolane">edudar-dev/rolane</a></footer>
</main>
</body>
</html>
`;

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

function pageResponse() {
  return new Response(PAGE, {
    headers: {
      "content-type": "text/html; charset=utf-8",
      "cache-control": `public, max-age=${CACHE_SECONDS}`,
    },
  });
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
