// Route tests for site/worker.js (D15). GitHub is replaced by an in-memory fetch.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, mock, test } from "node:test";
import { runInNewContext } from "node:vm";

import { edition } from "./edition.js";
import worker from "./worker.js";

const SITE = "https://rolane.example";
const RELEASES = "https://github.com/edudar-dev/rolane/releases";
const PINNED_TAG = "v0.3.0";
const NEWER_TAG = "v9.8.7";
const CACHE_SECONDS = 300;

test("Worker configuration targets the deployed Worker", () => {
  const config = JSON.parse(readFileSync(new URL("./wrangler.json", import.meta.url), "utf8"));
  assert.equal(config.name, "rolane-site");
});

const realFetch = globalThis.fetch;
beforeEach(() => {
  // The Worker logs why it falls back; the tests assert what it serves instead.
  mock.method(console, "warn", () => {});
  serveGitHub({});
});
afterEach(() => {
  globalThis.fetch = realFetch;
  mock.restoreAll();
});

// Answers each known URL with its response and everything else with 404. Like the real
// fetch, it follows a redirect unless the request asks for the redirect itself.
function serveGitHub(answers) {
  const requests = [];
  globalThis.fetch = async (url, init) => {
    requests.push({ url: String(url), init });
    const answer = answers[url];
    if (answer instanceof Error) throw answer;
    const response = answer ? answer() : new Response("Not Found", { status: 404 });
    const location = response.headers.get("location");
    return location && init?.redirect !== "manual" ? globalThis.fetch(location, init) : response;
  };
  return requests;
}

function latestRedirect(file, tag) {
  const location = `${RELEASES}/download/${tag}/${file}`;
  return {
    [`${RELEASES}/latest/download/${file}`]: () =>
      new Response(null, { status: 302, headers: { location } }),
  };
}

function asset(file, tag) {
  return {
    [`${RELEASES}/download/${tag}/${file}`]: () => new Response(`${file} of ${tag}`),
  };
}

function get(path) {
  return worker.fetch(new Request(`${SITE}${path}`));
}

async function assertInstaller(response, file, tag) {
  assert.equal(response.status, 200);
  assert.equal(response.headers.get("content-type"), "text/plain; charset=utf-8");
  assert.equal(response.headers.get("cache-control"), `public, max-age=${CACHE_SECONDS}`);
  assert.equal(response.headers.get("x-rolane-release"), tag);
  assert.equal(await response.text(), `${file} of ${tag}`);
}

for (const file of ["install.sh", "install.ps1"]) {
  test(`/${file} serves the latest release's asset`, async () => {
    serveGitHub({ ...latestRedirect(file, NEWER_TAG), ...asset(file, NEWER_TAG) });

    await assertInstaller(await get(`/${file}`), file, NEWER_TAG);
  });
}

test("asks Cloudflare to cache both GitHub requests for five minutes", async () => {
  const file = "install.sh";
  const requests = serveGitHub({ ...latestRedirect(file, NEWER_TAG), ...asset(file, NEWER_TAG) });

  await get(`/${file}`);

  assert.equal(requests.length, 2);
  for (const { init } of requests) {
    assert.deepEqual(init.cf, { cacheTtl: CACHE_SECONDS, cacheEverything: true });
  }
});

const unresolvedLatest = {
  "GitHub cannot be reached": new TypeError("network down"),
  "GitHub does not redirect": () => new Response("busy", { status: 503 }),
  "the redirect names no version": () =>
    new Response(null, { status: 302, headers: { location: `${RELEASES}/download/x/y` } }),
};

for (const [name, answer] of Object.entries(unresolvedLatest)) {
  test(`serves the pinned release when ${name}`, async () => {
    const file = "install.sh";
    serveGitHub({ [`${RELEASES}/latest/download/${file}`]: answer, ...asset(file, PINNED_TAG) });

    await assertInstaller(await get(`/${file}`), file, PINNED_TAG);
  });
}

test("serves the pinned release when the latest one lacks the asset", async () => {
  const file = "install.ps1";
  serveGitHub({ ...latestRedirect(file, NEWER_TAG), ...asset(file, PINNED_TAG) });

  await assertInstaller(await get(`/${file}`), file, PINNED_TAG);
});

test("answers 502 when neither release can be fetched", async () => {
  serveGitHub({});

  const response = await get("/install.sh");

  assert.equal(response.status, 502);
  assert.equal(response.headers.get("x-rolane-release"), null);
  assert.equal(response.headers.get("cache-control"), "no-store");
});

for (const path of ["/unknown", "/install", "/install.sh/", "/favicon.ico"]) {
  test(`${path} is 404`, async () => {
    serveGitHub({});

    assert.equal((await get(path)).status, 404);
  });
}

async function page(path = "/") {
  return (await get(path)).text();
}

for (const path of ["/", "/index.html"]) {
  test(`${path} is the landing page, cached for five minutes`, async () => {
    const response = await get(path);

    assert.equal(response.status, 200);
    assert.equal(response.headers.get("content-type"), "text/html; charset=utf-8");
    assert.equal(response.headers.get("cache-control"), `public, max-age=${CACHE_SECONDS}`);
    assert.match(await response.text(), /<h1>rolane<\/h1>/);
  });
}

test("the masthead links the current release and drops the fixed imprint", async () => {
  const location = `${RELEASES}/tag/${NEWER_TAG}`;
  const requests = serveGitHub({ [`${RELEASES}/latest`]: () =>
    new Response(null, { status: 302, headers: { location } }) });

  const html = await page();
  assert.ok(html.includes(`<a class="version" href="${location}">${NEWER_TAG}</a>`));
  assert.doesNotMatch(html, /edudar\.dev &nbsp; \/ &nbsp; v0\.1/);
  assert.equal(requests.length, 1);
  assert.equal(requests[0].init.redirect, "manual");
  assert.deepEqual(requests[0].init.cf, { cacheTtl: CACHE_SECONDS, cacheEverything: true });
  assert.ok(requests[0].init.signal instanceof AbortSignal);
});

for (const [name, answer] of Object.entries({
  "network failure": new TypeError("network down"),
  "timeout": new DOMException("timed out", "TimeoutError"),
  "missing redirect": () => new Response(null, { status: 503 }),
  "malformed tag": () => new Response(null, { status: 302,
    headers: { location: `${RELEASES}/tag/<bad>` } }),
  "other repository": () => new Response(null, { status: 302,
    headers: { location: `https://github.com/other/rolane/releases/tag/${NEWER_TAG}` } }),
  "non-redirect status": () => new Response(null, { status: 200,
    headers: { location: `${RELEASES}/tag/${NEWER_TAG}` } }),
})) {
  test(`the landing page omits the version after ${name}`, async () => {
    serveGitHub({ [`${RELEASES}/latest`]: answer });
    const response = await get("/");
    assert.equal(response.status, 200);
    assert.doesNotMatch(await response.text(), /class="version"|<bad>/);
  });
}

test("the product navigation has accessible labels and mobile icons", async () => {
  const header = (await page()).split("</header>")[0];
  for (const label of ["Docs", "Releases", "GitHub"]) {
    assert.ok(header.includes(`aria-label="${label}" title="${label}"`));
    assert.ok(header.includes(`<span>${label}</span>`));
  }
  assert.equal((header.match(/class="mobile-icon"/g) ?? []).length, 2);
});

test("an illustrated headline sits between the masthead and index", async () => {
  const html = await page();
  const [masthead, content] = html.split("</header>");
  const [spread] = content.split('<div class="index"');
  const headline = "<h2>Role identities<br>for <em>coding agents.</em></h2>";
  assert.ok(masthead.includes("<h1>rolane</h1>"));
  assert.match(spread, /^\s*<div class="spread">/);
  assert.ok(spread.includes(headline));
});

test("the introduction links directly to installation and setup", async () => {
  const html = await page();

  for (const [id, command] of [["install", "install.sh"], ["quick-start", "rolane init"]]) {
    const link = html.indexOf(`href="#${id}"`);
    const target = html.indexOf(`id="${id}"`);
    assert.ok(link >= 0 && link < target, `link to ${id}`);
    assert.ok(html.slice(target, html.indexOf("</section>", target)).includes(command), command);
  }
});

test("Quick start explains how to choose the app owner and name", async () => {
  const html = await page();
  const setup = html.split('id="quick-start"')[1].split("</section>")[0];
  assert.match(setup, /<code>--org<\/code>[^.]*organization/);
  assert.match(setup, /<code>--name<\/code>[^.]*app name/);
  assert.ok(setup.includes("your personal account"));
  assert.ok(setup.includes("rolane-&lt;role&gt;"));
  assert.ok(setup.includes("rolane init --help"));
  assert.ok(setup.includes("v0.3.0"));
  assert.ok(setup.includes('rolane init reviewer --org example-team --name "Example Team Reviewer"'));
});

test("the role model and versioned presets are reachable from the index", async () => {
  const html = await page();
  for (const id of ["how", "presets", "platforms"]) {
    assert.ok(html.includes(`href="#${id}"`), id);
    assert.ok(html.includes(`id="${id}"`), id);
  }
  assert.ok(html.includes("rolane as &lt;role&gt; &lt;command&gt;"));
  assert.ok(html.includes('aria-label="Role presets"'));
  assert.ok(html.includes("push to <code>main</code> or merge pull requests"));
});

for (const [role, example, issues] of [
  ["reviewer", "submit-review 14 --head 4f2c9ab --event APPROVE --body-file review.json", "Read"],
  ["implementer", "gh pr create --fill", "Read and write"],
]) {
  test(`the ${role} option connects its example, permissions, badge and setup`, async () => {
    const html = await page();
    assert.ok(html.includes(`<label for="role-${role}">${role}</label>`));
    const selection = `data-role="${role}"`;
    const permissions = html.split(`<article ${selection}`)[1]?.split("</article>")[0];
    assert.ok(permissions?.includes(`<dt>Issues</dt><dd>${issues}</dd>`));
    assert.ok(permissions.includes("<dt>Pull requests</dt><dd>Read and write</dd>"));
    assert.ok(permissions.includes("<dt>Contents</dt><dd>Read</dd>"));
    if (role === "implementer") assert.ok(permissions.includes("<dt>Checks</dt><dd>Read</dd>"));
    else assert.ok(!permissions.includes("<dt>Checks</dt>"));
    assert.ok(permissions.includes("<svg"));
    assert.ok(html.includes(`<pre ${selection}><code>rolane as <span>${role}</span> ${example}</code>`));
    assert.ok(html.includes(`<pre ${selection}><code>rolane init ${role}</code>`));
  });
}

test("circuit pulses reference unique paths", async () => {
  const html = await page();
  const ids = [...html.matchAll(/\sid="([^"]+)"/g)].map(match => match[1]);
  assert.equal(new Set(ids).size, ids.length);
  const uses = [...html.matchAll(/<use [^>]*href="#([^"]+)"/g)];
  const wires = [...html.matchAll(/<path id="wire-[^"]+" d="([^"]+)"/g)];
  assert.equal(wires.length, 2);
  assert.doesNotMatch(html, /class="edge tracks (port|return)/);
  assert.equal(new Set(wires.map(([, path]) => path)).size, wires.length);
  assert.equal(uses.filter(([, id]) => id.startsWith("wire-")).length, wires.length * 4);
  for (const [, id] of uses) assert.ok(ids.includes(id), id);
});

test("the banner bracket uses paired 45-degree PCB lines and circular vias", async () => {
  const html = await page();
  const [inlet] = html.match(/<svg class="edge tracks inlet"[\s\S]*?<\/svg>/);
  assert.doesNotMatch(inlet, /shape-rendering="crispEdges"/);
  assert.match(html, /\.spread \.inlet\s*\{[^}]*mask-image:\s*linear-gradient\(to right,/);
  assert.match(inlet, /stroke-linecap="round" stroke-linejoin="round"/);
  assert.match(inlet, /<circle r="2\.7" fill="var\(--page\)"/);
  assert.doesNotMatch(inlet, /<rect /);
  const paths = [...inlet.matchAll(/<path id="wire-mast-[^"]+" d="([^"]+)"/g)].map(([, d]) => d);
  assert.equal(paths.length, 2);
  for (const d of paths) {
    const pts = [...d.matchAll(/[ML](-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)/g)].map(([, x, y]) => [+x, +y]);
    assert.ok(pts.length >= 4);
    for (let i = 1; i < pts.length; i++) {
      const dx = Math.abs(pts[i][0] - pts[i - 1][0]);
      const dy = Math.abs(pts[i][1] - pts[i - 1][1]);
      assert.ok(dx < 0.05 || dy < 0.05 || Math.abs(dx - dy) < 0.05,
        `banner segment must be 0/45/90 deg, got dx=${dx}, dy=${dy}`);
    }
  }
});

test("desktop side gutters draw traced 0/45/90-degree PCB networks, horizontal fade and outward narrow routing", async () => {
  const html = await page();
  assert.match(html, /class="gutters" aria-hidden="true"/);
  assert.match(html, /\.gutter-left\s*\{[^}]*radial-gradient\(/);
  assert.match(html, /\.gutter-right\s*\{[^}]*radial-gradient\(/);
  assert.match(html, /\.gutter-left\s*\{[^}]*mask-image:\s*linear-gradient\(to left,[^;]*46%[^;]*68%[^;]*84%[^;]*96%/);
  assert.match(html, /\.gutter-right\s*\{[^}]*mask-image:\s*linear-gradient\(to right,[^;]*46%[^;]*68%[^;]*84%[^;]*96%/);
  assert.match(html, /\.connector-nodes\s*\{[^}]*filter:\s*drop-shadow\(/);
  const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map(([, code]) => code);
  assert.equal(scripts.length, 1);
  function element() {
    return { style: {}, children: [], attrs: {},
      setAttribute(name, value) { this.attrs[name] = String(value); },
      append(...nodes) { this.children.push(...nodes); },
      replaceChildren() { this.children = []; },
      animate(frames, options) { this.frames = frames; this.options = options; return this; } };
  }
  let gutterWidth = 620;
  const frameHeight = 1400;
  let rowOffsets = [340, 672, 963];
  const left = Object.assign(element(), { getBoundingClientRect: () => ({ top: 0, left: 0, width: gutterWidth, height: frameHeight }) });
  const right = Object.assign(element(), { getBoundingClientRect: () => ({ top: 0, left: 1800, width: gutterWidth, height: frameHeight }) });
  const frame = { getBoundingClientRect: () => ({ top: 0, height: frameHeight }) };
  const inlet = { getBoundingClientRect: () => ({ top: 62, bottom: 307, left: gutterWidth - 224, height: 245 }) };
  const rows = () => rowOffsets.map((top, i) => ({
    getBoundingClientRect: () => ({ top, bottom: top + (i === 2 ? 216 : i === 1 ? 291 : 332), height: i === 2 ? 216 : i === 1 ? 291 : 332 }),
  }));
  let observeCallback;
  const motion = { matches: true, addEventListener(_, redraw) { this.redraw = redraw; } };
  runInNewContext(scripts[0], {
    document: {
      querySelector: selector => selector === ".frame" ? frame : selector === ".gutter-left" ? left
        : selector === ".gutter-right" ? right : selector === ".spread .inlet" ? inlet : null,
      querySelectorAll: selector => selector === ".row" ? rows() : [],
      createElementNS: element,
    },
    matchMedia: () => motion,
    ResizeObserver: class { constructor(cb) { observeCallback = cb; } observe() {} },
    window: { addEventListener() {} },
  });
  function checkGeometry() {
    const phases = [];
    for (const [side, svg, contentX, outward] of [["left", left, gutterWidth, -1], ["right", right, 0, 1]]) {
      const markup = svg.children.map(child => child.innerHTML || "").join("\n");
      assert.match(markup, /stroke-linecap="round" stroke-linejoin="round"/);
      assert.match(markup, /class="connector-nodes"/);
      const polylines = [...markup.matchAll(/<polyline[^>]*points="([^"]+)"/g)].map(([, pts]) =>
        pts.trim().split(/\s+/).map(pair => pair.split(",").map(Number)));
      assert.ok(polylines.length >= 15, `${side} gutter renders traced PCB network`);
      for (const pts of polylines) {
        for (let i = 1; i < pts.length; i++) {
          const dx = Math.abs(pts[i][0] - pts[i - 1][0]);
          const dy = Math.abs(pts[i][1] - pts[i - 1][1]);
          assert.ok(dx < 0.05 || dy < 0.05 || Math.abs(dx - dy) < 0.05,
            `${side} segment must be 0/45/90 deg, got dx=${dx}, dy=${dy}`);
        }
      }
      const vias = [...markup.matchAll(/<circle cx="([^"]+)" cy="([^"]+)" r="2\.1"[^>]*stroke-width="([^"]+)"/g)];
      assert.equal(vias.length, side === "left" ? 4 : 7, `${side} divider and footer via count`);
      for (const [, x, y, stroke] of vias) {
        const clearance = (Number(x) - contentX) * outward - 2.1 - Number(stroke) / 2;
        assert.ok(clearance >= 10, `${side} via painted clearance: ${clearance}px`);
        const atVia = point => point[0] === Number(x) && point[1] === Number(y);
        const trace = polylines.find(pts => atVia(pts[0]) || atVia(pts.at(-1)));
        assert.ok(trace, `${side} via joins a trace`);
        const next = atVia(trace[0]) ? trace[1] : trace.at(-2);
        assert.ok((next[0] - Number(x)) * outward > 0.5, `${side} trace leads outward`);
      }
      const pulses = svg.children.filter(child => child.frames);
      assert.ok(pulses.length >= 4 && pulses.every(p => p.startTime === 0 && p.frames[0].opacity === 0 && p.frames.at(-1).opacity === 0));
      const starts = pulses.map(({ frames }) => {
        const firstTravel = frames.findIndex(frame => frame.transform !== frames[0].transform);
        assert.ok(firstTravel > 0, "pulse travels along its trace");
        return frames[firstTravel - 1].offset;
      });
      assert.equal(new Set(starts).size, starts.length, `${side} pulses start at distinct offsets`);
      phases.push(starts[0]);
    }
    assert.notEqual(...phases, "left and right pulse phases differ");
  }
  checkGeometry();
  assert.ok(left.children[0].innerHTML.includes(`points="${gutterWidth - 200}.0,306.0`), "left conduit continues the banner drop");
  const beforeLeft = left.children[0].innerHTML;
  rowOffsets = [340, 820, 1140];
  observeCallback();
  assert.notEqual(left.children[0].innerHTML, beforeLeft, "resize re-anchors gutters to updated row positions");
  for (const width of [80, 720]) {
    gutterWidth = width;
    observeCallback();
    checkGeometry();
  }
  motion.matches = false;
  motion.redraw();
  assert.equal(left.children.filter(child => child.frames).length, 0);
  assert.equal(right.children.filter(child => child.frames).length, 0);
});

test("an app can use the same edition without CLI content or role artwork", () => {
  const html = edition({
    name: "Example App", hue: 245, tagline: "A file manager", description: "Manage files.",
    icon: "<svg></svg>", links: '<a href="/docs">Docs</a>', index: [["files", "Files"]],
    rows: [{ content: '<section id="files">Browse files</section>' }],
    footer: "Example license",
  });
  assert.ok(html.includes("<h1>Example App</h1>"));
  assert.ok(html.includes('href="#files"'));
  assert.ok(html.includes("Browse files"));
  assert.match(html, /--hue:\s*245;/);
  assert.doesNotMatch(html, /class="spread"|rolane|reviewer|implementer|undefined|<script/);
});

test("the page gives the install and quick start commands", async () => {
  const html = await page();

  for (const command of [
    "curl -fsSL https://rolane.edudar.dev/install.sh | sh",
    "irm https://rolane.edudar.dev/install.ps1 | iex",
    "rolane init reviewer",
    "rolane init implementer",
    "rolane status",
  ]) {
    assert.ok(html.includes(command), command);
  }
});

test("each installation choice includes its own instructions", async () => {
  const html = await page();

  for (const [method, command] of [
    ["Scripts", "curl -fsSL https://rolane.edudar.dev/install.sh | sh"],
    ["Homebrew", "brew install edudar-dev/rolane/rolane"],
    ["npm", "npm install --global @edudar.dev/rolane"],
    ["uv", "uv tool install rolane"],
    ["Archive", "sha256sum --ignore-missing -c SHA256SUMS.txt"],
  ]) {
    const start = html.indexOf(`>${method}</label>`);
    assert.ok(start >= 0, method);
    const instructions = html.slice(start, html.indexOf("</div>", start));
    assert.ok(instructions.includes(`<pre><code>${command}</code></pre>`), command);
  }
});

test("the page names every released target", async () => {
  const html = await page();

  for (const target of ["macos-arm64", "macos-x64", "linux-x64", "linux-arm64", "windows-x64"]) {
    assert.ok(html.includes(target), target);
  }
});

test("the page loads nothing from another origin", async () => {
  const html = await page();

  assert.doesNotMatch(html, /<script[^>]+src=|<iframe|\ssrcset=|@import|url\(|\ssrc=/);
  for (const [, href] of html.matchAll(/<link\b[^>]*\shref="([^"]*)"/g)) {
    assert.match(href, /^data:/);
  }
});

test("the masthead draws the rolane mark from assets/icons", async () => {
  const svg = readFileSync(new URL("../assets/icons/rolane.svg", import.meta.url), "utf8");
  const shapes = svg.match(/<(rect|path)\b[^>]*\/>/g);
  const html = await page();
  assert.ok(shapes.length > 0);
  for (const shape of shapes) assert.ok(html.includes(shape), shape);
});
