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

// Sprite coordinates are in whole pixels on the landscape's 480 × 180 grid.
function robot() {
  return `<g fill="var(--tile)" color="var(--brand)">
    <path d="M-3 1h6v6h-2v4h10v1h3v2h2v5h2v2h1v7h-3v3h-2v2h-3v2h3v2h2v7h-2v2h-4v-2h-1v3h2v4h-2v1h-7v-5h-4v5h-7v-1h-2v-4h2v-3h-1v2h-4v-2h-2v-7h2v-2h3v-2h-3v-2h-2v-3h-3v-7h1v-2h2v-5h2v-2h3v-1h10v-4h-2z"/>
    <path fill="color-mix(in oklch, currentColor 60%, var(--tile))" d="M-17 21h34v5h-34zM-12 14h24v2h2v13h-2v2h-24v-2h-2v-13h2zM-9 35h18v10h-18zM-14 38h3v5h-3zM11 38h3v5h-3zM-1 3h2v2h-2zM-11 48h7v2h-7zM4 48h7v2h-7z"/>
    <path fill="currentColor" d="M-12 14h22v2h2v12h-2v1h-22v-2h-2v-11h2zM-9 35h15v8h-15zM-14 38h3v2h-3zM11 38h2v2h-2z"/>
    <path fill="var(--mark)" d="M-11 13h21v1h-21zM-13 16h2v-2h5v2h-5v3h-2zM-9 35h12v1h-12zM-11 48h4v1h-4zM4 48h4v1h-4z"/>
    <path d="M-11 18h18v1h2v8h-2v1h-18v-1h-1v-8h1zM-5 38h9v4h-9z"/>
    <path class="eyes" fill="var(--mark)" d="M-8 21h3v5h-3zM2 21h3v5h-3z"/>
    <path fill="var(--mark)" d="M-4 39h3v2h-3zM1 39h1v2h-1z"/>
    <g class="bubble">
      <path stroke="var(--tile-rim, none)" d="M-9-26h18v2h2v2h2v13h-2v2h-2v2h-5v2h-2v2h-4v-4h-7v-2h-2v-2h-2v-13h2v-2h2z"/>
      <path fill="currentColor" opacity=".22" d="M-9-26h2v21h-2z"/>
      <path fill="currentColor" d="M-9-21h2v5h-2zM-9-13h2v5h-2z"/>
      <path fill="var(--mark)" d="M-5-20h3v3h-3zM0-20h7v3h-7zM-5-13h3v3h-3zM0-13h7v3h-7z"/>
    </g>
  </g>`;
}

function pines(color, positions) {
  return `<g fill="${color}">${positions.map(([x, y, size]) =>
    `<use href="#pine" transform="translate(${x} ${y}) scale(${size})"/>`).join("")}</g>`;
}

/** Decorative artwork, independent of the page's text and navigation. */
function landscape() {
  return `<svg class="scene" viewBox="0 0 480 180" shape-rendering="crispEdges" aria-hidden="true">
    <defs>
      <path id="pine" d="M0 0h1v5h1v3h2v2h-2v2h2v2h2v2h-3v2h2v2h2v2h2v2h-7v6h-3v-6h-7v-2h2v-2h2v-2h2v-2h-3v-2h2v-2h2v-2h-2v-2h2v-3h1z"/>
      <path id="cloud" d="M0 0h6v-2h8v-3h4v-4h4v-2h9v2h5v4h5v-2h7v2h4v3h9v2h7v2h-68zM-9 5h13v1h-13zM9 5h22v2h-22zM53 6h9v1h-9z"/>
      <g id="bloom">
        <path fill="var(--tile)" d="M0 0v-6h2v3h2v-2h2v3h-2v2zM-4 0v-3h-3v-2h4v2h1v3z"/>
        <path fill="var(--brand)" d="M-1-9h4v3h-4zM6-5h3v2h-3zM-7-7h2v2h-2z"/>
        <path fill="var(--mark)" d="M0-10h2v2h-2zM-5-6h1v2h-1z"/>
      </g>
      <path id="star" d="M0-4h1v3h1v1h2v1h-2v1h-1v3h-1v-3h-1v-1h-2v-1h2v-1h1z"/>
    </defs>
    <g fill="var(--cloud)">
      <use href="#cloud" transform="translate(246 37) scale(.61)"/>
      <use href="#cloud" transform="translate(380 24) scale(1.6)"/>
      <use href="#cloud" x="241" y="74"/><use href="#cloud" x="438" y="71"/>
      <use href="#cloud" x="-48" y="103"/>
    </g>
    <g fill="oklch(99% 0.005 var(--hue))">
      <path d="M257 88h5v-4h6v-2h18v2h6v4h5v4h4v7h2v17h-2v7h-4v4h-5v4h-6v2h-18v-2h-6v-4h-5v-4h-4v-7h-2v-17h2v-7h4z"/>
      <use href="#star" x="300" y="32"/><use href="#star" x="361" y="74"/>
      <use href="#star" x="419" y="55"/><use href="#star" x="248" y="91"/>
      <path d="M264 23h2v2h-2zM335 19h2v2h-2zM368 38h2v2h-2zM400 91h2v2h-2z"/>
    </g>
    <path fill="var(--haze)" d="M239 106h7v-2h16v2h7v2h-30zM288 99h29v2h-29zM274 116h41v2h-41z"/>
    <path fill="var(--far)" d="M-800 142H96v5h58v-4h21v-3h9v-4h12v-5h8v-4h8v-5h6v-3h7v4h4v3h6v4h10v3h8v-5h6v-3h6v-4h4v3h5v4h8v3h19v-8h78v-8h14v-6h9v-4h6v-5h4v-4h7v5h6v4h8v5h12v-8h9v-4h9v-6h7v-7h8v-4H1200v99H-800z"/>
    <path fill="var(--ridge)" d="M-800 132H1v4h10v4h11v5h9v3h13v5h25v4h43v-2h19v-3h15v-3h20v2h12v3h21v-3h8v-4h9v-3h8v-3h10v-3h10v4h9v4h11v4h24v-6h8v-6h12v-7h16v-4h88v-7h11v-4h8v-4h10v-4h9v-5h7v-4H1200v81H-800z"/>
    ${pines("var(--ridge)", [[-75,71,3],[-53,98,1.5],[-43,86,2], [17,127,.8],[29,137,.6],[213,135,.6],[224,127,.8],[232,132,.6],
      [417,101,1],[427,89,1.4],[436,99,.8],[457,69,1.5],[466,80,1],[514,57,2],[539,31,3],[562,46,2]])}
    <path fill="var(--woods)" d="M-800 144H15v5h12v4h8v4h11v4h21v4h36v4h30v4h39v-3h25v-4h13v-4h23v-3h13v-4h11v-4h17v-9h133v-9h22v-6h19v-8h10v-6H1200v67H-800z"/>
    ${pines("var(--woods)", [[-102,35,4.7],[-68,102,2],[-44,66,3.5],[-20,78,3],[2,89,2.5],[15,127,1.2],[27,142,.7],[37,140,.9],
      [49,142,1],[69,154,.6],[84,150,.8],[193,158,.6],[230,143,.9],[244,135,1],
      [257,111,1.7],[270,127,1],[424,97,1.8],[444,64,2.8],[463,77,1.8],[486,36,3.4],
      [510,68,2],[527,56,2.6],[560,14,4.5]])}
    <path fill="var(--tile)" d="M-800 157H13v5h11v5h17v5h21v3h25v3h24v2H-800zM237 180v-5h8v-6h11v-5h12v-9h-5v-12h6v-5h17v-4h21v-2h92v3h17v4h22v-5h13v-5H1200v51z"/>
    ${pines("var(--tile)", [[-88,79,3.6],[-57,57,4.2],[-30,121,2],[-13,97,3],[12,125,1.6],
      [23,148,1],[456,93,2],[480,53,3.5],[501,79,2.3],[533,68,3],[570,53,4]])}
    <path fill="oklch(41% 0.066 var(--hue))" d="M263 143h6v-5h17v-4h21v-2h92v3h17v4h22v5h-42v-3h-15v4h-48v-3h-19v4h-17v4h-11v9h-6v-6h-7v-3h-10zM269 157h5v6h-5zM304 152h12v4h-12zM296 156h5v8h-5zM356 150h21v3h-21z"/>
    <path fill="var(--brand)" d="M263 143h6v-5h17v-4h21v-2h92v3h17v4h-26v-3h-71v2h-23v4h-17v3h-16zM272 147h6v3h-6zM292 145h5v2h-5z"/>
    <path fill="var(--mark)" d="M269 138h17v-4h21v-2h47v2h-45v2h-17v4h-23zM263 143h9v2h-9z"/>
    <path fill="oklch(33% 0.05 var(--hue))" d="M309 132h42v2h-42zM375 132h16v2h-16zM337 159h6v3h-6zM326 163h6v9h-3v-5h-3zM396 147h9v3h-9zM409 147h8v6h-4v6h-4zM269 172h9v3h-9zM366 167h21v2h-21z"/>
    <use href="#bloom" x="299" y="135"/><use href="#bloom" x="410" y="137"/>
    <use href="#bloom" transform="translate(281 139) scale(.65)"/>
    <use href="#bloom" transform="translate(424 140) scale(.7)"/>
    <g transform="translate(330 72) scale(1.15)">${robot()}</g>
    <g fill="var(--tile)" stroke="var(--tile-rim, none)">
      <path d="M381 57h4v4h-4zM382 61h2v67h5v4h-12v-4h5zM369 85h28v2h-28z"/>
      <path d="M359 72h4v-2h4v-2h4v-2h3v5h21v-4h12v3h-3v3h-2v2h2v3h3v3h-12v-5h-21v5h-3v-2h-4v-2h-4v-2h-4z"/>
      <path fill="var(--brand)" d="M379 70h8v8h-8zM397 69h6v2h-2v2h-4z"/>
    </g>
  </svg>`;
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
  --sky: linear-gradient(var(--code), var(--page) 42%, var(--haze) 75%);
  --cloud: var(--surface);
  --haze: oklch(88% 0.05 var(--hue));
  --far: oklch(81% 0.06 var(--hue));
  --ridge: oklch(69% 0.075 var(--hue));
  --woods: oklch(48% 0.07 var(--hue));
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
    --sky: linear-gradient(var(--page), var(--tile) 45%, var(--haze) 86%);
    --cloud: oklch(33% 0.045 var(--hue));
    --haze: oklch(59% 0.09 var(--hue));
    --far: oklch(46% 0.08 var(--hue));
    --ridge: oklch(38% 0.06 var(--hue));
    --woods: oklch(30% 0.05 var(--hue));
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
.hero { position: relative; isolation: isolate; overflow: hidden; background: var(--sky); }
.scene { position: absolute; z-index: -1; left: 50%; bottom: 0; transform: translateX(-50%);
  width: clamp(66rem, 100%, 94rem); overflow: visible; }
.intro { min-height: clamp(26rem, 37.5vw, 35.25rem); padding: 3.7rem 0 7.8rem;
  display: flex; flex-direction: column; justify-content: center; }
.intro h2 { margin: 0; font-size: clamp(2.55rem, 4.8vw, 4.35rem); font-weight: 730;
  letter-spacing: -0.02em; word-spacing: 0.035em; line-height: 1.06; }
.intro h2 span { color: var(--link); }
.intro p { margin: 1.3rem 0 1.8rem; max-width: min(47%, 28em); line-height: 1.55;
  font-size: clamp(1rem, 1.35vw, 1.2rem); }
.actions { gap: 0.85rem; flex-wrap: wrap; }
.button { gap: 0.6rem; justify-content: center; padding: 0.7rem 1.1rem; font-weight: 600;
  border-radius: 0.6rem; background: var(--surface); border: 1px solid var(--border); }
.button:hover { box-shadow: 0 3px 0 var(--border); }
.primary { background: var(--link); color: var(--surface); border-color: transparent; }
nav .button { padding: 0.4rem 0.85rem; gap: 0.45rem; }
@media (prefers-reduced-motion: no-preference) {
  .bubble { animation: float 2s ease-in-out 2 alternate; }
  .eyes { transform-origin: center; transform-box: fill-box; animation: blink 4s; }
  @keyframes float { to { transform: translateY(-3px); } }
  @keyframes blink { 45%, 50% { transform: scaleY(1); } 47% { transform: scaleY(.2); } }
}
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
  .intro { padding: 2.5rem 0 min(73vw, 30rem); align-items: center; text-align: center; }
  .intro h2 { font-size: clamp(1.8rem, 9.3vw, 3.5rem); }
  .intro p { max-width: 29em; margin: 1rem 0 1.4rem; }
  .scene { width: min(205%, 84rem); left: max(8%, 50% - 17rem); }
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
</style>
</head>
<body>
<header class="wrap">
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
<main>
<div class="hero">
${landscape()}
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
<footer>MIT license. <a href="https://github.com/edudar-dev/rolane">edudar-dev/rolane</a></footer>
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
