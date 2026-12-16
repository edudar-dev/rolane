// Route tests for site/worker.js (D15). GitHub is replaced by an in-memory fetch.
import assert from "node:assert/strict";
import { afterEach, beforeEach, mock, test } from "node:test";

import worker from "../../site/worker.js";

const SITE = "https://rolane.example";
const RELEASES = "https://github.com/edudar-dev/rolane/releases";
const PINNED_TAG = "v0.1.0";
const NEWER_TAG = "v9.8.7";
const CACHE_SECONDS = 300;

const realFetch = globalThis.fetch;
beforeEach(() => {
  // The Worker logs why it falls back; the tests assert what it serves instead.
  mock.method(console, "warn", () => {});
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
