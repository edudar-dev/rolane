// The rolane.edudar.dev Worker (D15). Deployed by hand: see docs/DISTRIBUTION.md.

const RELEASES = "https://github.com/edudar-dev/rolane/releases";
// Served when the latest release cannot be fetched, so it has to be a published one.
const PINNED_TAG = "v0.1.0";
const CACHE_SECONDS = 300;
const INSTALLER_PATHS = new Set(["/install.sh", "/install.ps1"]);
const EDGE_CACHE = { cf: { cacheTtl: CACHE_SECONDS, cacheEverything: true } };
const TAG_IN_DOWNLOAD_URL = /\/releases\/download\/(v\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\//;

export default {
  /**
   * Serves the installers of the latest GitHub release; any other path is 404.
   * @param {Request} request
   * @returns {Promise<Response>}
   */
  async fetch(request) {
    const { pathname } = new URL(request.url);
    if (INSTALLER_PATHS.has(pathname)) return installer(pathname.slice(1));
    return textResponse(404, "Not Found\n");
  },
};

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
