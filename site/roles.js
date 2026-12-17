// v0.1 presets. Adding a role here updates the controls, badge, example and setup together.
const PRESETS = [
  {
    name: "reviewer", hue: 290, pose: "translate(38 18) rotate(-5)",
    mark: "M-8 43h3v3h3v3h3v-3h3v-3h3v-3h3v-3h3v-3h3v-3h4v3h3v4h-3v3h-3v3h-3v3h-3v3h-3v3H5v3H2v3h-5v-3h-3v-3h-3v-3h-3v-4h4Z",
    summary: "Submits reviews, leaves inline comments and tracks verified threads.",
    writes: ["Pull requests"], reads: ["Contents", "Issues"],
    example: "List review threads on PR #14", command: "threads 14",
  },
  {
    name: "implementer", hue: 355, pose: "translate(48 18) rotate(5)",
    mark: "M-3 33H0v-3h4v3h3v3h3v3h3v3h3v5h-3v3h-3v3H7v3H4v3H0v-3h-3v-4h3v-3h3v-3h3v-3H3v-3H0v-3h-3Z",
    summary: "Opens pull requests, posts comments and replies in review threads.",
    writes: ["Pull requests", "Issues"], reads: ["Contents", "Checks"],
    example: "View PR #14 with the GitHub CLI", command: "gh pr view 14",
  },
];

/** The preset picker, examples and setup commands share one selection. */
export function roleGuide() {
  return {
    mascot: MASCOT,
    styles: STYLES,
    overview: `<section class="how" id="how">
<h2>How it works</h2>
<p>A coding agent runs <code>rolane as &lt;role&gt; &lt;command&gt;</code> without using your
personal credentials. Each role has its own bot identity and permissions. In v0.1, each bot
is a GitHub App you own.</p>
<div class="flow">
${step(AGENT, "Agent", "Runs a command")}<i></i>
${step(KEY, "Role", "Limits access")}<i></i>
${step(FOLDER, "Repository", "Shows the bot’s name")}
</div>
${PRESETS.map(example).join("\n")}
</section>
<section class="preset" id="presets">
<h2>Role presets</h2>
<div class="choices" role="group" aria-label="v0.1 role presets">
${PRESETS.map(choice).join("\n")}
</div>
<div aria-live="polite">${PRESETS.map(permissions).join("\n")}</div>
<p class="note">By default, bots can’t push to <code>main</code> or merge pull requests.</p>
</section>`,
    setup: PRESETS.map(({ name }) =>
      `<pre data-role="${name}"><code>rolane init ${name}</code></pre>`).join("\n"),
  };
}

function step(art, name, caption) {
  return `<div><svg aria-hidden="true" viewBox="0 0 56 56" shape-rendering="crispEdges"
    fill="var(--tile)">${art}</svg><strong>${name}</strong><small>${caption}</small></div>`;
}

function choice({ name }, index) {
  return `<input type="radio" name="role" id="role-${name}"${index === 0 ? " checked" : ""}>
<label for="role-${name}">${name}</label>`;
}

function example({ name, example, command }) {
  return `<span class="caption" data-role="${name}">Example · ${example}</span>
<pre data-role="${name}"><code>rolane as <span>${name}</span> ${command}</code></pre>`;
}

function permissions(preset) {
  const { name, summary, writes, reads } = preset;
  return `<article data-role="${name}" class="permissions" aria-label="${name}">
${badge(preset)}
<h3>${name}</h3>
<p>${summary}</p>
<span class="caption">Default permissions</span>
<dl>
${writes.map(scope => `<dt>${scope}</dt><dd>Read and write</dd>`).join("\n")}
${reads.map(scope => `<dt>${scope}</dt><dd>Read</dd>`).join("\n")}
</dl>
</article>`;
}

const STYLES = `
body {
  --outline: var(--tile); --bark: oklch(43% .075 var(--hue)); --pink: oklch(84% .094 342);
  --light: oklch(94% .045 348);
}
@media (prefers-color-scheme: dark) {
  body { --outline: #412d48; --bark: #775180; --pink: #ebaacb; --light: #ffe4eb; }
}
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
.choices { display: flex; flex-wrap: wrap; align-items: center; gap: .45rem; margin-bottom: 1rem; }
.choices label {
  font-size: .91rem; font-weight: 590; letter-spacing: -.01em; padding: .26rem .12rem; border-radius: 0;
  border-bottom: 2px solid transparent;
}
.choices label + input + label { margin-left: .6rem; }
.choices input:checked + label { color: var(--link); background: transparent; border-color: currentColor; }
.choices label:hover { color: var(--link); background: none; }
@media (max-width: 69rem) {
  .flow small { font-size: .78rem; }
}
@media (max-width: 57rem) {
  .flow small { font-size: .88rem; }
}
@media (max-width: 39rem) {
  .flow { grid-template-columns: 1fr 5% 1fr 5% 1fr; margin: 1.15rem 0; }
  .flow i { margin: 1.65rem 0 0; }
  .flow svg { width: 3.25rem; height: 3.25rem; }
  .flow small { font-size: .8rem; }
  .flow strong { font-size: .9rem; }
  .flow i:after { width: .36rem; height: .36rem; top: -.29rem; }
  .how > p:first-of-type { font-size: 1rem; }
  .choices label { font-size: .86rem; }
  .choices { gap: .16rem; }
  .caption { font-size: .69rem; }
}
@media (max-width: 24rem) {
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
.preset { position: relative; isolation: isolate; }
.preset h2, .preset .choices, .permissions { width: 58%; }
.pass { width: 41%; position: absolute; right: -.3rem; top: -1.8rem; overflow: hidden; z-index: -1; }
.permissions p { font-size: .96rem; text-wrap: pretty; line-height: 1.45; }
.permissions .caption { margin: 1.25rem 0 .36rem; }
dl { margin: 0; display: grid; grid-template-columns: 1fr auto; font-size: .895rem; }
dt, dd { margin: 0; padding: .32rem 0; border-top: 1px solid var(--border); }
dd { font-weight: 540; color: var(--link); text-align: right; }
.preset .note { font-size: .88rem; color: var(--muted); margin-top: 1.1rem; }
@media (max-width: 69rem) {
  .pass { width: 39%; }
  .preset h2, .preset .choices, .permissions { width: 61%; }
}
@media (max-width: 57rem) {
  .pass { top: 0; width: 37%; max-width: 13rem; }
}
@media (max-width: 39rem) {
  .preset .choices { width: 63%; }
  .permissions { width: 60%; }
  .permissions p { font-size: .91rem; }
  .pass { top: 0; width: 39%; max-width: 12rem; }
  .preset h2 { width: 62%; }
  dl { font-size: .8rem; }
}
@media (max-width: 24rem) {
  .pass { width: 35%; }
  .preset .choices { width: 65%; }
  dl { font-size: .76rem; }
}
@media (prefers-reduced-motion: no-preference) {
  .pass g.swing { transform-origin: 44px 0; animation: swing .54s steps(4); }
  @keyframes swing {
    0% { transform: rotate(-6deg); }
    55% { transform: rotate(3deg); }
    100% { transform: rotate(0); }
  }
}
@media screen {
  ${PRESETS.map(({ name }) =>
    `main:has(#role-${name}:not(:checked)) [data-role="${name}"] { display: none; }`).join("\n  ")}
}
@supports selector(:has(*)) {
  @media screen { .permissions h3 { display: none; } }
}
@supports not selector(:has(*)) {
  .pass { display: none; }
}
@media print {
  .pass, .choices { display: none; }
  .permissions { width: 100%; }
}
`;

const MASCOT = `<svg class="edge peek" viewBox="-36 -32 72 41" aria-hidden="true" shape-rendering="crispEdges" xmlns="http://www.w3.org/2000/svg">
<g transform="translate(0 -31)" fill="var(--outline)">
<path d="M-3 0h6v6h-2v4h10v1h3v2h2v5h2v2h1v7h-3v3h-2v2h-28v-2h-2v-3h-3v-7h1v-2h2v-5h2v-2h3v-1h10V6h-2z"/>
<path fill="var(--bark)" d="M-17 20h34v5h-34zM-12 13h24v2h2v13h-2v2h-24v-2h-2v-13h2z"/>
<path fill="var(--brand)" d="M-12 13h22v2h2v12h-2v1h-22v-2h-2v-11h2z"/>
<path fill="var(--light)" d="M-1 2h2v2h-2z"/>
<path fill="var(--mark)" d="M-11 12h21v1h-21zM-13 15h2v-2h5v2h-5v3h-2z"/>
<path d="M-10 17h19v1h2v8H9v1h-19v-1h-2v-8h2z"/>
<path class="eyes" fill="var(--mark)" d="M-8 20h3v5h-3zM2 20h3v5H2z"/>
<path fill="var(--pink)" d="M-13 26h3v2h-3zM8 26h3v2H8z"/>
<path d="M-19 30h2v-2h8v2h2v6h-2v2h-8v-2h-2zM7 30h2v-2h8v2h2v6h-2v2H9v-2H7z"/>
<path fill="var(--brand)" d="M-17 31h2v-1h4v1h2v4h-8zM9 31h2v-1h4v1h2v4H9z"/>
<path fill="var(--mark)" d="M-16 31h5v1h-5zM10 31h5v1h-5z"/>
<path fill="var(--bark)" d="M-15 33h1v2h-1zM-12 33h1v2h-1zM11 33h1v2h-1zM14 33h1v2h-1z"/>
</g><path transform="translate(-26 -13) scale(1)" fill="var(--brand)" d="M-1-4h2v3h3v2H1v3h-2V1h-3v-2h3z"/>
<path transform="translate(23 -21) scale(0.75)" fill="var(--pink)" d="M-1-4h2v3h3v2H1v3h-2V1h-3v-2h3z"/>
<path transform="translate(30 -9) scale(0.5)" fill="var(--bark)" d="M-1-4h2v3h3v2H1v3h-2V1h-3v-2h3z"/></svg>`;

const AGENT = `<g transform="translate(28 1)"><g fill="var(--tile)" color="var(--brand)">
    <path d="M-3 1h6v6h-2v4h10v1h3v2h2v5h2v2h1v7h-3v3h-2v2h-3v2h3v2h2v7h-2v2h-4v-2h-1v3h2v4h-2v1h-7v-5h-4v5h-7v-1h-2v-4h2v-3h-1v2h-4v-2h-2v-7h2v-2h3v-2h-3v-2h-2v-3h-3v-7h1v-2h2v-5h2v-2h3v-1h10v-4h-2z"/>
    <path fill="color-mix(in oklch, currentColor 60%, var(--tile))" d="M-17 21h34v5h-34zM-12 14h24v2h2v13h-2v2h-24v-2h-2v-13h2zM-9 35h18v10h-18zM-14 38h3v5h-3zM11 38h3v5h-3zM-1 3h2v2h-2zM-11 48h7v2h-7zM4 48h7v2h-7z"/>
    <path fill="currentColor" d="M-12 14h22v2h2v12h-2v1h-22v-2h-2v-11h2zM-9 35h15v8h-15zM-14 38h3v2h-3zM11 38h2v2h-2z"/>
    <path fill="var(--mark)" d="M-11 13h21v1h-21zM-13 16h2v-2h5v2h-5v3h-2zM-9 35h12v1h-12zM-11 48h4v1h-4zM4 48h4v1h-4z"/>
    <path d="M-11 18h18v1h2v8h-2v1h-18v-1h-1v-8h1zM-5 38h9v4h-9z"/>
    <path class="eyes" fill="var(--mark)" d="M-8 21h3v5h-3zM2 21h3v5h-3z"/>
    <path fill="var(--mark)" d="M-4 39h3v2h-3zM1 39h1v2h-1z"/>
    </g></g>`;
const KEY = `<g transform="translate(0 1)">
<path d="M32 3h14v3h4v4h3v15h-3v4h-4v3H34v-2h-3v4h-4v4h-4v6h-7v7H2V39h3v-3h3v-3h3v-3h3v-3h3v-3h3v-3h3V10h3V6h6z"/>
<path fill="var(--brand)" d="M32 6h14v3h2v3h2v11h-3v4h-4v2h-8v-2h-5v3h-3v4h-7v7h-7v7H5v-7h3v-3h3v-3h3v-3h3v-3h3v-3h3v-3h3V12h3V9h3z"/>
<path fill="var(--mark)" d="M32 7h11v2h-9v3h-5V9h3zM6 41h3v-3h3v-3h3v-3h3v-3h3v-3h3v-3h3v3h-3v3h-3v3h-3v3h-3v3h-3v3H9v3H6z"/>
<path d="M36 11h9v3h2v6h-2v3h-9v-3h-2v-6h2z"/>
<path fill="var(--page)" d="M37 14h7v6h-7z"/></g>`;
const FOLDER = `<path d="M4 9h20v4h5v3h23v4h3v26h-3v4H4v-4H1V12h3z"/>
<path fill="var(--brand)" d="M4 12h17v4h5v3h23v4H4zM4 26h48v18h-3v3H7v-3H4z"/>
<path fill="var(--mark)" d="M5 26h46v3H5zM5 13h16v2H5z"/>
<path d="M17 32h6v6h-6zM25 34h8v3h-8zM34 32h6v6h-6zM19 38h2v4h15v-3h-2v1H21v-2z"/>`;

// Pixel lettering on the badge. Names outside this small alphabet use SVG text.
const LETTERS = {
  a: ["1110", "0001", "0111", "1001", "0111"],
  e: ["0110", "1001", "1111", "1000", "0111"],
  i: ["1", "0", "1", "1", "1", "1", "1"],
  l: ["110", "010", "010", "010", "010", "010", "001"],
  m: ["11010", "10101", "10101", "10101", "10101"],
  n: ["1110", "1001", "1001", "1001", "1001"],
  o: ["0110", "1001", "1001", "1001", "0110"],
  p: ["0000", "0000", "1110", "1001", "1001", "1001", "1110", "1000", "1000"],
  r: ["1011", "1100", "1000", "1000", "1000"],
  t: ["0000", "0100", "1111", "0100", "0100", "0100", "0011"],
  v: ["10001", "10001", "10001", "01010", "00100"],
  w: ["10001", "10001", "10101", "10101", "01010"],
};

function lettering(word, y, scale) {
  const labelWidth = 52;
  const glyphs = Array.from(word, letter => LETTERS[letter]);
  if (glyphs.some(glyph => !glyph)) {
    return `<text x="-26" y="${y + 8}" font-size="8" textLength="${labelWidth}" fill="var(--mark)">${word}</text>`;
  }
  let x = 0;
  let path = "";
  for (const rows of glyphs) {
    const top = rows.length === 5 ? 2 : 0;
    rows.forEach((row, line) => {
      for (const run of row.matchAll(/1+/g)) {
        const size = run[0].length;
        path += `M${x + run.index} ${line + top}h${size}v1h-${size}z`;
      }
    });
    x += rows[0].length + 1;
  }
  const fit = Math.min(scale, labelWidth / (x - 1));
  return `<path transform="translate(-26 ${y}) scale(${fit})" fill="var(--mark)" d="${path}"/>`;
}

function badge({ name, hue, pose, mark }) {
  return `<svg class="pass" viewBox="0 0 88 136" aria-hidden="true" shape-rendering="crispEdges" xmlns="http://www.w3.org/2000/svg" color="oklch(74% .095 ${hue})" fill="var(--tile)">
<g class="swing"><g transform="${pose}">
<path fill="var(--text)" opacity=".13" transform="translate(3 4)" d="M-28 0H28v2h4v4h2v88h-2v4h-4v2h-56v-2h-4v-4h-2V6h2V2h4Z"/>
<path d="M-28 0H28v2h4v4h2v88h-2v4h-4v2h-56v-2h-4v-4h-2V6h2V2h4ZM-8 -34h16v33H-8z"/>
<path fill="currentColor" d="M-6 -34H6v24H-6z"/>
<path fill="#fff" opacity=".5" d="M-5 -34h2v24h-2z"/>
<path fill="#130b23" opacity=".32" d="M3 -34h3v24H3z"/>
<path fill="#564062" d="M-28 2h56v2h2v2h2v88h-2v2h-2v2h-56v-2h-2v-2h-2V6h2V4h2z"/>
<path fill="currentColor" d="M-28 2h56v2h2v2h-58v88h-4V6h2V4h2z"/>
<path fill="var(--mark)" d="M-28 2h12v2h-12zM-32 6h2v17h-2z"/>
<path fill="#372440" d="M-27 5h54v2h2v86h-2v2h-54v-2h-2V7h2z"/>
<path d="M-29 68h6v-6h6v-6h6v-6h6v-6h6v-6h6v-6h6v-6h6v-6h6v-6h4v79h-2v2h-54v-2h-2Z"/>
<path fill="#160f20" d="M-9 4H9v5H-9z"/>
<path d="M-10 -11h20v9H6v3H4v7h-8V1h-2v-3h-4Z"/>
<path fill="#9d8ca9" d="M-8 -9H8v5H2V6h-4V-4h-6Z"/>
<path fill="var(--mark)" d="M-8 -9H6v2H-8zM-6 -7h3v3h-3zM-2 -4h2V5h-2Z"/>
${lettering("rolane", 11, 1.23)}
<path fill="currentColor" d="M16 13h3v3h-3zM21 13h5v3h-5zM16 18h3v3h-3zM21 18h5v3h-5z"/>
<path fill="currentColor" d="M-24 25h48v2h2v33h-2v2h-48v-2h-2V27h2Z"/>
<path fill="var(--mark)" opacity=".65" d="M-24 25h48v2h-48zM-26 27h2v31h-2Z"/>
<path opacity=".26" d="M-19 25h4v37h-4ZM-24 60h48v2h-48zM24 27h2v33h-2z"/>
<path d="M-19 33h4v21h-4Z${mark}"/>
${lettering(name, 65, 1.32)}
<path fill="currentColor" d="M-26 79h52v1h-52Z"/>
<path fill="var(--mark)" d="M-26 84h2v7h-2ZM-23 84h1v7h-1ZM-21 84h3v7h-3ZM-17 84h1v7h-1ZM-15 84h1v7h-1ZM-13 84h2v7h-2ZM-10 84h1v7h-1ZM-8 84h1v7h-1ZM-6 84h3v7h-3ZM-2 84h1v7h-1ZM0 84h2v7h-2ZM3 84h1v7h-1ZM5 84h1v7h-1ZM7 84h2v7h-2ZM10 84h3v7h-3ZM14 84h1v7h-1ZM16 84h2v7h-2ZM19 84h1v7h-1ZM21 84h1v7h-1ZM23 84h2v7h-2Z"/>
</g></g></svg>`;
}
