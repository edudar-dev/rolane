import { circuits } from "./circuits.js";

/**
 * Build the shared page from trusted source literals, never request parameters.
 * Give each row one or two sections of HTML. The index links to IDs in those rows.
 * Product artwork, copy, links and additional styles come from the calling site.
 */
export function edition({ name, hue, icon, tagline, description, mascot = "", links,
  index, imprint, styles = "", rows, footer }) {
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
<main>
<header>
${circuits.header}
${mascot}
${icon}
<h1>${name}</h1><span>${tagline}</span>
<nav aria-label="Product">${links}</nav>
</header>
<div class="index" role="navigation" aria-label="On this page">
${contents}
<span>${imprint}</span>
</div>
${rows.map(rowMarkup).join("\n")}
</main>
<footer>
${circuits.footer}
${footer}
</footer>
</div>
</body>
</html>
`;
}

function rowMarkup({ id, content }, position) {
  return `<div class="row"${id ? ` id="${id}"` : ""}>
${position ? circuits.divider(position) : ""}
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
nav a { gap: .42rem; text-decoration: none; color: var(--text); }
nav a:hover, .index a:hover { text-decoration: underline; }
.index {
  flex-wrap: wrap; gap: 1.8rem; padding: .76rem 0; border-bottom: 3px double var(--text);
  font: 600 .77rem/1.45 var(--mono); text-transform: uppercase; letter-spacing: .085em;
}
.index a { gap: .52rem; text-decoration: none; }
.index span { color: var(--muted); margin-left: auto; }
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
.how > p:first-of-type { font-size: 1.05rem; text-wrap: pretty; max-width: 37em; }
.flow {
  display: grid; grid-template-columns: 1fr 12% 1fr 12% 1fr; text-align: center; align-items: start;
  margin: 1.45rem 0;
}
.flow div { display: grid; justify-items: center; }
.flow svg { width: 4.25rem; height: 4.25rem; overflow: visible; }
.flow strong { font: 600 1.02rem/1.45 var(--mono); margin: .5rem 0 .15rem; }
.flow small { color: var(--muted); font-size: .86rem; line-height: 1.35; text-wrap: balance; }
.flow i { border-top: 2px dashed var(--brand); align-self: start; margin: 2.2rem .2rem 0; position: relative; }
.flow i:after {
  content: ""; width: .52rem; height: .52rem; position: absolute; right: 0; top: -.38rem;
  border-right: 2px solid var(--link); border-top: 2px solid var(--link); transform: rotate(45deg);
}
.caption {
  display: block; color: var(--muted); font: 600 .73rem/1.4 var(--mono); letter-spacing: .09em;
  text-transform: uppercase;
}
.how pre { margin-top: .4rem; margin-bottom: 0; }
.how pre span { color: var(--link); font-weight: 650; }
.methods, .choices { display: flex; flex-wrap: wrap; align-items: center; gap: .25rem; }
input[type=radio] { position: absolute; opacity: 0; pointer-events: none; }
label { cursor: pointer; }
.methods label, .choices label { font-size: .92rem; font-weight: 590; padding: .36rem .72rem; border-radius: .28rem; }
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
.choices { gap: .45rem; margin-bottom: 1rem; }
.choices label {
  font-size: .91rem; letter-spacing: -.01em; padding: .26rem .12rem; border-radius: 0;
  border-bottom: 2px solid transparent;
}
.choices label + input + label { margin-left: .6rem; }
.choices input:checked + label { color: var(--link); background: transparent; border-color: currentColor; }
.choices label:hover { color: var(--link); background: none; }
@media screen {
  .methods input:not(:checked) + label + div { display: none; }
}
ul { padding-left: 1.1rem; margin: 0; }
li { margin-bottom: .4rem; }
footer { padding: 1.5rem 0 2.5rem; font-size: .88rem; color: var(--muted); }
@media (max-width: 69rem) {
  .row { grid-template-columns: 1fr 1fr; }
  .flow small { font-size: .78rem; }
  .methods label { padding: .4rem .53rem; }
}
@media (max-width: 57rem) {
  header > span { display: none; }
  main, footer { width: min(90%, 42rem); }
  .row { display: block; padding: 0; }
  .row > section { padding: 1.55rem 0; }
  .row > section + section { border-left: none; border-top: 1px solid var(--border); padding: 1.55rem 0; }
  .index { gap: 1rem; font-size: .71rem; }
  .index span { display: none; }
  .flow small { font-size: .88rem; }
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
  .flow { grid-template-columns: 1fr 5% 1fr 5% 1fr; margin: 1.15rem 0; }
  .flow i { margin: 1.65rem 0 0; }
  .flow svg { width: 3.25rem; height: 3.25rem; }
  .flow small { font-size: .8rem; }
  .flow strong { font-size: .9rem; }
  .flow i:after { width: .36rem; height: .36rem; top: -.29rem; }
  .methods { column-gap: .1rem; }
  .methods label { font-size: .81rem; padding: .42rem .3rem; }
  pre { font-size: .8rem; padding: .75rem .55rem; }
  .how > p:first-of-type { font-size: 1rem; }
  .choices label { font-size: .86rem; }
  .choices { gap: .16rem; }
  .caption { font-size: .69rem; }
}
@media (max-width: 24rem) {
  nav { gap: .6rem; font-size: .78rem; }
  header .icon { width: 1.75rem; height: 1.75rem; }
  h1 { font-size: 1.93rem; }
  .flow strong { font-size: .82rem; }
  .flow small { font-size: .75rem; }
  .choices label { font-size: .82rem; }
}
@media (prefers-reduced-motion: no-preference) {
  .eyes { transform-origin: center; transform-box: fill-box; animation: blink 3.2s; }
  @keyframes blink {
    45%, 52% { transform: scaleY(1); }
    48% { transform: scaleY(.15); }
  }
}
@media (forced-colors: active) {
  input:checked + label { text-decoration: underline; }
}
`;
