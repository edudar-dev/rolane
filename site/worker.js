// The rolane.edudar.dev Worker (D15). Deployed by hand: see docs/DISTRIBUTION.md.

import { circuits } from "./circuits.js";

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
<meta name="description" content="A CLI that gives coding agents a separate identity and scoped permissions for each role.">
<link rel="icon" href="data:image/svg+xml,${encodeURIComponent(iconSvg(ROLANE_ICON))}">
<style>
:root {
  color-scheme: light dark;
  --hue: 320;
  --tile: oklch(25% 0.045 var(--hue));
  --mark: oklch(94% 0.012 var(--hue));
  --brand: oklch(74% 0.095 var(--hue));
  --page: oklch(97.5% 0.010 var(--hue));
  --surface: oklch(100% 0 var(--hue));
  --code: oklch(94% 0.014 var(--hue));
  --border: oklch(87% 0.016 var(--hue));
  --text: oklch(22% 0.020 var(--hue));
  --muted: oklch(48% 0.020 var(--hue));
  --link: oklch(45% 0.115 var(--hue));
}
@media (prefers-color-scheme: dark) {
  :root {
    --page: oklch(15% 0.014 var(--hue));
    --surface: oklch(20% 0.016 var(--hue));
    --code: oklch(12% 0.012 var(--hue));
    --border: oklch(29% 0.020 var(--hue));
    --text: oklch(93% 0.010 var(--hue));
    --muted: oklch(68% 0.018 var(--hue));
    --link: oklch(76% 0.095 var(--hue));
    --tile-rim: oklch(100% 0 0 / 0.14);
  }
}
* { box-sizing: border-box; }
body { margin: 0; background: var(--page); color: var(--text); line-height: 1.6;
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif; }
.wrap { width: min(88%, 70rem); margin-inline: auto; }
a { color: var(--link); text-underline-offset: 0.2em; }
header, nav, .actions, .button { display: flex; align-items: center; }
header { flex-wrap: wrap; gap: 0.7rem; padding-block: 1.2rem; }
h1 { margin: 0; font-size: 1.65rem; letter-spacing: -0.026em; }
nav { margin-left: auto; gap: clamp(1rem, 3vw, 2.25rem); font-size: 0.95rem; font-weight: 550; }
nav a, .button { color: inherit; text-decoration: none; }
nav a:hover { color: var(--link); }
.intro { padding-block: 2.5rem; }
.intro h2 { margin: 0; font-size: clamp(2.55rem, 4.8vw, 4.35rem); font-weight: 730;
  letter-spacing: -0.02em; word-spacing: 0.035em; line-height: 1.06; }
.intro h2 span { color: var(--link); }
.intro p { margin: 1.3rem 0 1.8rem; max-width: 35em; line-height: 1.55;
  font-size: clamp(1rem, 1.35vw, 1.2rem); }
.actions { gap: 0.85rem; flex-wrap: wrap; }
.button { gap: 0.6rem; justify-content: center; padding: 0.7rem 1.1rem; font-weight: 600;
  border-radius: 0.6rem; background: var(--surface); border: 1px solid var(--border); }
.button:hover { box-shadow: 0 3px 0 var(--border); }
.primary { background: var(--link); color: var(--surface); border-color: transparent; }
nav .button { padding: 0.4rem 0.85rem; gap: 0.45rem; }
h2 { margin: 0 0 1.25rem; font-size: 1.85rem; letter-spacing: -0.02em; }
h3 { margin: 1rem 0 0.35rem; font-size: 1rem; }
section { max-width: 52rem; padding: 2.5rem 0; margin: auto; border-top: 1px solid var(--border); }
section > :last-child, .methods p:last-child { margin-bottom: 0; }
pre, code { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
code { font-size: 0.88em; overflow-wrap: anywhere; }
pre { margin: 0; padding: 0.8rem 0.9rem; background: var(--code); border: 1px solid var(--border);
  border-radius: 8px; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 0.84rem; }
pre code { font-size: inherit; user-select: all; }
.methods { display: flex; flex-wrap: wrap; gap: 0.25rem; }
.methods input { position: absolute; opacity: 0; pointer-events: none; }
.methods label { cursor: pointer; padding: 0.4rem 0.85rem; font-weight: 600;
  font-size: 0.95rem; border-radius: 0.5rem; }
.methods label:hover { background: var(--code); }
.methods input:focus-visible + label { outline: 2px solid var(--link); outline-offset: 2px; }
.methods input:checked + label { background: var(--link); color: var(--surface); }
.methods div { order: 1; width: 100%; }
@media screen {
  .methods input:not(:checked) + label + div { display: none; }
}
@media (forced-colors: active) {
  .methods input:checked + label { text-decoration: underline; }
}
ul { margin: 0; padding-left: 1.2rem; }
.icon { display: block; flex: none; width: 2.5rem; height: 2.5rem; border-radius: 15.625%;
  box-shadow: 0 0 0 1px var(--tile-rim, transparent); }
.roles { max-width: 64rem; display: grid; grid-template-columns: repeat(auto-fit, minmax(22rem, 1fr));
  gap: 1.6rem; padding-block: 2.5rem; border: 0; }
.roles h2 { grid-column: 1 / -1; margin: 0; font-size: 1.4rem; }
.role { display: flex; gap: 1.1rem; padding: 1.35rem; background: var(--surface);
  border: 1px solid var(--border); border-radius: 1rem; }
.role .icon { width: 3rem; height: 3rem; }
.role h3 { margin: 0; font-size: 1.3rem; line-height: 1.2; letter-spacing: -0.02em; }
.role p { margin: 0.45rem 0 0; color: var(--muted); }
.limit { grid-column: 1 / -1; text-align: center; margin: 0; font-size: 0.94rem; }
.limit svg { vertical-align: -0.15em; margin-right: 0.35rem; }
footer { padding-block: 2rem; text-align: center; color: var(--muted); font-size: 0.85rem; }
@media (max-width: 52rem) {
  .intro { padding: 2.5rem 0; align-items: center; text-align: center; }
  .intro h2 { font-size: clamp(1.8rem, 9.3vw, 3.5rem); }
  .intro p { max-width: 29em; margin: 1rem 0 1.4rem; }
  .actions { justify-content: center; }
  .roles { grid-template-columns: 1fr; max-width: 30rem; padding: 1.5rem 0; gap: 1rem; }
  .role { padding: 1rem; gap: 0.85rem; }
  .limit { text-align: left; }
}
@media (max-width: 36rem) {
  header { gap: 0.45rem; padding-block: 0.9rem; }
  header .icon { width: 2rem; height: 2rem; }
  h1 { font-size: 1.35rem; }
  nav, .actions { font-size: 0.875rem; gap: 0.75rem; }
  nav .button svg { display: none; }
  .button, nav .button { padding: 0.6rem 0.75rem; }
  nav .button { border: none; background: transparent; padding: 0; }
  .methods { column-gap: 0; }
  .methods label { padding: 0.45rem 0.3rem; font-size: 0.85rem; }
  pre { padding: 0.7rem 0.6rem; font-size: 0.77rem; }
}
${circuits.styles}
</style>
</head>
<body class="frame">
<main>
<header class="wrap">
${circuits.header}
${iconSvg(ROLANE_ICON)}
<h1>rolane</h1>
<nav>
<a href="https://github.com/edudar-dev/rolane#readme">Docs</a>
<a href="https://github.com/edudar-dev/rolane/releases">Releases</a>
<a class="button" href="https://github.com/edudar-dev/rolane">
<svg width="19" height="19" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
<path d="M12 0a12 12 0 0 0-3.8 23.4c.6.1.8-.3.8-.6v-2.3c-3.34.72-4.04-1.42-4.04-1.42-.55-1.39-1.34-1.76-1.34-1.76-1.09-.74.08-.73.08-.73 1.21.08 1.84 1.24 1.84 1.24 1.07 1.83 2.81 1.3 3.5.99.1-.78.41-1.31.76-1.61-2.67-.3-5.47-1.33-5.47-5.93 0-1.31.47-2.38 1.24-3.22-.12-.3-.54-1.52.12-3.18 0 0 1.01-.32 3.3 1.23a11.5 11.5 0 0 1 6.01 0c2.29-1.55 3.3-1.23 3.3-1.23.66 1.66.24 2.88.12 3.18a4.63 4.63 0 0 1 1.24 3.22c0 4.61-2.81 5.62-5.48 5.92.43.37.81 1.1.81 2.22v3.38c0 .32.22.71.83.59A12 12 0 0 0 12 0Z"/>
</svg>GitHub</a>
</nav>
</header>
<div class="intro wrap">
<h2>Role identities<br>for <span>coding agents.</span></h2>
<p>Give each role its own bot account with only the permissions it needs. The rolane CLI
uses GitHub Apps in v0.1 so agents can work without your personal credentials.</p>
<div class="actions">
<a class="button primary" href="#install">
<svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
<path d="M10 1v12m-5-5 5 5 5-5M2 13v5h16v-5"/></svg>Install rolane</a>
<a class="button" href="#quick-start">Quick start <span aria-hidden="true">→</span></a>
</div>
</div>
<div class="wrap">
<section class="roles">
<h2>v0.1 presets</h2>
<div class="role">
${iconSvg(REVIEWER_ICON)}
<div>
<h3>reviewer</h3>
<p>Leaves inline comments, submits reviews and tracks the threads it has verified.</p>
</div>
</div>
<div class="role">
${iconSvg(IMPLEMENTER_ICON)}
<div>
<h3>implementer</h3>
<p>Opens pull requests, posts comments and replies to reviewers in the same thread.</p>
</div>
</div>
<p class="limit"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
<rect x="3" y="7" width="10" height="8" rx="1.5"/><path d="M5 7V4a3 3 0 0 1 6 0v3"/></svg>
The default permissions exclude pushing to <code>main</code> and merging pull requests.</p>
</section>

<section id="install">
<h2>Install</h2>
<div class="methods" role="group" aria-label="Installation method">
<input type="radio" name="method" id="scripts" checked><label for="scripts">Scripts</label>
<div>
<h3>macOS and Linux</h3>
<pre><code>curl -fsSL https://rolane.edudar.dev/install.sh | sh</code></pre>
<h3>Windows (PowerShell)</h3>
<pre><code>irm https://rolane.edudar.dev/install.ps1 | iex</code></pre>
<p>The installers check the download against the release's <code>SHA256SUMS.txt</code>.
<code>install.sh</code> installs to <code>~/.local/bin</code> and says so if that is not on
your <code>PATH</code>; <code>install.ps1</code> installs to
<code>%LOCALAPPDATA%\\rolane\\bin</code> and adds it to your user <code>PATH</code>. Set
<code>ROLANE_INSTALL_DIR</code> to install elsewhere.</p>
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
<p>Run the command for each preset you want to use. Your browser opens to confirm, and the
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

</div>
</main>
<footer class="wrap">${circuits.footer}MIT license. <a href="https://github.com/edudar-dev/rolane">edudar-dev/rolane</a></footer>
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
