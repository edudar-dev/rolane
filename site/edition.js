import { circuits } from "./circuits.js";

/**
 * Build the shared page from trusted source literals, never request parameters.
 * Give each row one or two sections of HTML. The index links to IDs in those rows.
 * Supply an optional spread with trusted artwork and headline markup below the masthead.
 * Product artwork, copy, links and additional styles come from the calling site.
 */
export function edition({ name, hue, icon, tagline, description, mascot = "", links,
  spread, gutters = "", script = "", index, version = "", styles = "", rows, footer }) {
  const contents = index.map(([id, title], i) =>
    `<a href="#${id}"><b>${String(i + 1).padStart(2, "0")}</b> ${title}</a>`).join("\n");
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${name}: ${tagline}</title>
<meta name="description" content="${description}">
<link rel="icon" href="data:image/svg+xml,${encodeURIComponent(icon)}">
<style>
:root { --hue: ${hue}; }
${LAYOUT}
${circuits.styles}
${styles}
</style>
</head>
<body>
<div class="frame">
${gutters}
<main${spread ? ' class="illustrated"' : ""}>
<header>
${spread ? "" : circuits.header + mascot}
${icon}
<h1>${name}</h1>${version}${spread ? "" : `<span>${tagline}</span>`}
<nav aria-label="Product">${links}</nav>
</header>
${spread ? spreadMarkup(spread) : ""}
<div class="index" role="navigation" aria-label="On this page">
${contents}
</div>
${rows.map(rowMarkup).join("\n")}
</main>
<footer>
${footer}
</footer>
</div>
${script}
</body>
</html>
`;
}

function spreadMarkup({ artwork, headline }) {
  return `<div class="spread">
<div class="panorama" aria-hidden="true">${artwork}</div>
${circuits.header}
<h2>${headline}</h2>
</div>`;
}

function rowMarkup({ id, content }) {
  return `<div class="row"${id ? ` id="${id}"` : ""}>
${content}
</div>`;
}

const LAYOUT = `
:root {
  color-scheme: light dark;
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
html { scroll-padding-top: 1rem; }
body {
  margin: 0; background: var(--page); color: var(--text);
  font: 1rem/1.55 -apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif;
  --serif: Georgia, "Times New Roman", serif; --mono: ui-monospace, Menlo, Consolas, monospace;
  --gutter: clamp(1.3rem, 2.6vw, 2.5rem);
}
main, footer { width: min(91%, 74rem); margin: auto; }
a { color: var(--link); text-underline-offset: .23rem; }
a:hover { color: var(--text); }
header, nav, .index, .index a, nav a { display: flex; align-items: center; }
header {
  flex-wrap: wrap; border-top: 5px solid var(--text); border-bottom: 1px solid var(--text);
  gap: .8rem; padding: 1.2rem 0 1.35rem;
}
header .icon { width: 3rem; height: 3rem; box-shadow: 0 0 0 1px var(--tile-rim, transparent); border-radius: 16%; }
h1 { margin: 0; font: bold clamp(2.5rem, 4.4vw, 3.55rem)/1 var(--serif); letter-spacing: -.055em; }
header > span {
  border-left: 1px solid var(--border); padding-left: 1.4rem; margin-left: .7rem;
  font: italic clamp(1rem, 1.55vw, 1.32rem)/1.5 var(--serif); color: var(--link);
}
nav {
  flex-wrap: wrap; margin-left: auto; gap: clamp(1rem, 2.4vw, 2rem); font-weight: 570;
  font-size: .94rem;
}
nav .mobile-icon { display: none; }
nav a { gap: .42rem; text-decoration: none; color: var(--text); }
nav a:hover, .index a:hover { text-decoration: underline; }
.index {
  flex-wrap: wrap; gap: 1.8rem; padding: .76rem 0; border-bottom: 3px double var(--text);
  font: 600 .77rem/1.45 var(--mono); text-transform: uppercase; letter-spacing: .085em;
}
.index a { gap: .52rem; text-decoration: none; }
h2 {
  margin: 0 0 .9rem; font: normal clamp(1.75rem, 2.45vw, 2.15rem)/1.1 var(--serif);
  letter-spacing: -.035em;
}
h3 { font-size: .98rem; margin: 1em 0 .4em; }
p { margin: 0 0 .85rem; }
section > :last-child, article > :last-child, details > :last-child { margin-bottom: 0; }
code, pre { font-family: var(--mono); overflow-wrap: anywhere; }
code { font-size: .91em; }
pre {
  margin: .55rem 0 1rem; font-size: .89rem; line-height: 1.6; padding: .74rem 1rem;
  background: var(--code); border-left: 3px solid var(--brand); white-space: pre-wrap;
}
pre code { font-size: inherit; user-select: all; }
.row {
  display: grid; grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr); padding-block: 1.8rem;
  border-bottom: 1px solid var(--text);
}
.row > section { min-width: 0; padding-right: var(--gutter); }
.row > section:only-of-type { grid-column: 1 / -1; padding-right: 0; }
.row > section + section { border-left: 1px solid var(--border); padding-right: 0; padding-left: var(--gutter); }
.methods { display: flex; flex-wrap: wrap; align-items: center; gap: .25rem; }
input[type=radio] { position: absolute; opacity: 0; pointer-events: none; }
label { cursor: pointer; }
.methods label { font-size: .92rem; font-weight: 590; padding: .36rem .72rem; border-radius: .28rem; }
label:hover { background: var(--code); }
input:checked + label { color: var(--surface); background: var(--link); }
input:focus-visible + label, a:focus-visible, summary:focus-visible {
  outline: 2px solid var(--link); outline-offset: 2px;
}
.methods div { order: 1; width: 100%; }
.methods div p { font-size: .94rem; }
details { margin: 1rem 0; }
summary { cursor: pointer; color: var(--link); font-size: .94rem; font-weight: 550; }
summary + p { margin-top: .8rem; }
@media screen {
  .methods input:not(:checked) + label + div { display: none; }
}
ul { padding-left: 1.1rem; margin: 0; }
li { margin-bottom: .4rem; }
footer { padding: 1.5rem 0 2.5rem; font-size: .88rem; color: var(--muted); }
@media (max-width: 69rem) {
  .row { grid-template-columns: 1fr 1fr; }
  .methods label { padding: .4rem .53rem; }
}
@media (max-width: 57rem) {
  header > span { display: none; }
  main, footer { width: min(90%, 42rem); }
  .row { display: block; padding: 0; }
  .row > section { padding: 1.55rem 0; }
  .row > section + section { border-left: none; border-top: 1px solid var(--border); padding: 1.55rem 0; }
  .index { gap: 1rem; font-size: .71rem; }
}
@media (max-width: 39rem) {
  header { gap: .5rem; padding: .9rem 0; }
  header .icon { width: 2.1rem; height: 2.1rem; }
  h1 { font-size: 2.12rem; }
  nav { gap: .82rem; font-size: .84rem; }
  nav svg { display: none; }
  .index { font-size: .67rem; gap: .55rem; letter-spacing: .02em; justify-content: space-between; }
  .index a { flex: 1 1 min-content; max-width: max-content; }
  .index b { display: none; }
  .methods { column-gap: .1rem; }
  .methods label { font-size: .81rem; padding: .42rem .3rem; }
  pre { font-size: .8rem; padding: .75rem .55rem; }
}
@media (max-width: 24rem) {
  nav { gap: .6rem; font-size: .78rem; }
  header .icon { width: 1.75rem; height: 1.75rem; }
  h1 { font-size: 1.93rem; }
}
@media (forced-colors: active) {
  input:checked + label { text-decoration: underline; }
}
.illustrated { padding-top: 0; }
.illustrated header { border: 0; padding-block: 1rem; }
.illustrated header::before { display: none; }
.illustrated header .icon { flex: none; width: 2.35rem; height: auto; }
.illustrated h1 { font-size: 2.65rem; }
.version { font: 600 .83rem var(--mono); text-decoration: none; overflow-wrap: anywhere; min-width: 0; }
.version:hover { text-decoration: underline; }
.illustrated .index { padding-block: .9rem; }
.spread {
  position: relative; isolation: isolate; min-height: clamp(200px, 26vw, 345px);
  display: flex; align-items: center; padding: 0 0 2.2% 5%;
}
.panorama {
  position: absolute; inset-block: 0; left: 50%; transform: translateX(-50%);
  width: 100vw; overflow: hidden; z-index: -1; border-block: 1px solid var(--text);
}
.spread h2 { margin: 0; font: bold clamp(36px, 5.22vw, 69px)/.99 var(--serif); letter-spacing: -.05em; }
.spread em { font-weight: 400; color: var(--link); letter-spacing: -.06em; }
.spread .inlet {
  height: 100%; width: auto; top: 0; bottom: 0;
  left: calc(-1 * min(16rem, max(0px, 50vw - min(45.5vw, 37rem) - 0.5rem)));
}
@media (max-width: 57rem) {
  .illustrated h1 { font-size: 2rem; }
}
@media (max-width: 39rem) {
  .spread {
    min-height: clamp(244px, 65vw, 338px); padding: 0; align-items: start; justify-content: center;
  }
  .spread h2 { font-size: clamp(32px, 8.5vw, 46px); text-align: center; margin-top: 5vw; }
  .spread .inlet { display: none; }
  .illustrated header { justify-content: flex-start; gap: .45rem; padding-block: .6rem; }
  .illustrated h1 { font-size: 1.8rem; }
  .illustrated header .icon { width: 1.7rem; }
  .version { font-size: .7rem; }
  .illustrated nav { margin-right: -12px; gap: 0; flex-wrap: nowrap; }
  .illustrated nav a { justify-content: center; width: 44px; height: 44px; }
  .illustrated nav a:hover { color: var(--link); }
  .illustrated nav a span { display: none; }
  .illustrated nav .mobile-icon, .illustrated nav a svg { display: block; width: 20px; height: 20px; }
}
@media (max-width: 22rem) {
  .illustrated header { gap: .32rem; }
  .illustrated h1 { font-size: 1.55rem; }
  .illustrated nav a { width: 42px; }
}
`;
