// Each wire follows a horizontal lead, a staircase and a final run to its pad.
// Tuples are [color, y, bend x, steps, rise per step, final run, delay in seconds].
const MAST = {
  placement: "inlet", box: "0 -64 272 64", weight: 3, trail: 38,
  wires: [["link", -33, 28, 3, 6, 84, 8.5], ["brand", -48, 67, 3, 6, 138, .72],
    ["track", -61, 96, 2, 6, 48, 16.7]],
};
const BASE = {
  ...MAST, placement: "return", box: "0 -66 246 66",
  wires: [["link", -31, 22, 3, 6, 125, 1.42], ["brand", -47, 61, 3, 6, 147, 10.3],
    ["track", -58, 96, 2, 6, 31, 17.8]],
};
const RIGHT = {
  placement: "port", box: "0 -50 72 100", weight: 2, trail: 17,
  wires: [["link", 0, 0, 0, 0, 68, 18.9], ["brand", -25, 12, 2, 6, 24, 4.1],
    ["track", 39, 2, 4, -6, 9, 11.3]],
};
const LEFT = {
  ...RIGHT, placement: "port reverse",
  wires: [["link", 0, 0, 0, 0, 68, 13.9], ["track", -36, 5, 4, 5, 12, 21.2],
    ["brand", 23, 16, 2, -5, 28, 6.2]],
};

function circuit(name, edge) {
  const wires = edge.wires.map((wire, i) => trace(`wire-${name}-${i}`, edge, wire));
  return `<svg class="edge tracks ${edge.placement}" viewBox="${edge.box}"
  aria-hidden="true" shape-rendering="crispEdges">${wires.join("\n")}</svg>`;
}

function trace(id, { weight, trail }, [color, y, bend, count, rise, run, delay]) {
  const lead = 5000; // Only the part inside the viewport is visible.
  const step = Math.abs(rise);
  const padX = bend + count * step + run;
  const padY = y + count * rise;
  const length = lead + padX + count * step;
  const stairs = `v${rise}h${step}`.repeat(count);
  return `<path id="${id}" d="M-${lead} ${y}H${bend}${stairs}h${run}" fill="none"
  stroke="var(--wire-color, var(--${color}))" stroke-width="var(--weight, ${weight})"/>
<g class="pad" transform="translate(${padX} ${padY})">
  <rect x="-5" y="-5" width="11" height="11" fill="var(--${color})"/>
  <rect x="-2" y="-2" width="5" height="5" fill="var(--page)"/>
</g>
<g class="signal" style="--delay:${delay}s; --stop:-${length - trail}">
  <use class="tail" href="#${id}"/><use class="pulse" href="#${id}"/>
  <use class="halo" href="#${id}"/><use class="tip" href="#${id}"/>
  <g class="landing" transform="translate(${padX} ${padY})">
    <rect x="-8" y="-8" width="17" height="17" opacity=".16"/>
    <rect x="-5" y="-5" width="11" height="11"/>
    <rect x="-2" y="-2" width="5" height="5" fill="var(--head)"/>
  </g>
</g>`;
}

const STYLES = `
.edge { position: absolute; pointer-events: none; user-select: none; overflow: visible; }
main { --mascot: clamp(6rem, 9.7vw, 9.7rem); padding-top: calc(1.2rem + var(--mascot) * .431); }
.peek { width: var(--mascot); right: -1.1rem; top: -5px; transform: translateY(-78.05%); }
@media (max-width: 57rem) {
  .peek { right: -.6rem; }
}
@media (max-width: 47rem) {
  main { --mascot: 5.7rem; }
}
.frame { overflow: clip; --track: color-mix(in oklch, var(--brand) 60%, var(--link)); }
header, .row, footer { position: relative; }
.inlet { left: 0; bottom: calc(100% + 6px); height: calc(var(--mascot) * .414); width: auto; }
@media (prefers-color-scheme: dark) {
  .frame { --track: oklch(56% .105 var(--hue)); }
  .tracks { --brand: oklch(68% .13 var(--hue)); --link: oklch(82% .07 var(--hue)); }
}
header:before {
  content: ""; height: 5px; background: var(--text); position: absolute; top: -5px; left: -100vw;
  right: -100vw;
}
.port { top: 0; right: 0; transform: translate(100%, -50%) scaleX(-1); width: min(calc(50vw - 50%), 54px); }
.port.reverse { right: auto; left: 0; transform: translate(-100%, -50%); }
@media (max-width: 47rem) {
  .port { width: 5%; }
  .port > path, .port .pad { display: none; }
  .port > path:first-child { display: block; stroke-width: 7; }
}
@media print {
  .edge, header:before { display: none; }
}
.signal { display: none; }
.return { top: .4rem; right: 0; width: clamp(10rem, 18vw, 16rem); transform: scale(-1); }
@media (max-width: 47rem) {
  .return { top: auto; bottom: .5rem; width: 8.5rem; }
  footer { padding-bottom: 3.4rem; }
}
@property --jitter { syntax: "<time>"; inherits: true; initial-value: 0s; }
@supports (animation-delay:random(0s, 1s)) {
  .port .signal { --jitter: random(-.75s, .75s); }
  @media (min-width: 47.01rem) {
    .port.tracks { transform-origin: 50% 0; scale: 1 random(.92, 1.08); }
  }
}
@media screen and (prefers-reduced-motion: no-preference) {
  .tracks {
    --signal: oklch(53% .215 calc(var(--hue) + 32)); --head: oklch(47% .19 calc(var(--hue) + 12));
    --entry: -4880;
  }
  .port.tracks { --entry: -4983; }
  .signal { display: inline; --cycle: 24s; }
  .port .signal { --cycle: 25.7s; }
  .port.reverse .signal { --cycle: 22.9s; }
  .return .signal { --cycle: 26.6s; }
  /* Align the front of each dash with the tip as it crosses the stepped path. */
  .signal use, .landing {
    opacity: 0; animation: transmit var(--cycle) linear calc(var(--delay) + var(--jitter, 0s)) infinite;
  }
  .signal use { --wire-color: var(--signal); stroke-dasharray: 0 var(--lead) var(--span) 8000; }
  .signal .tail { --lead: 0; --span: 38; --weight: 3; --alpha: .34; }
  .signal .pulse { --lead: 20; --span: 18; --weight: 3; --alpha: .88; }
  .signal .halo { --lead: 28; --span: 10; --weight: 11; --alpha: .16; }
  .signal .tip { --lead: 31; --span: 7; --weight: 7; --alpha: 1; --wire-color: var(--head); }
  .landing { animation-name: arrive; fill: var(--signal); }
  .port .signal .tip { --weight: 5; --span: 5; --lead: 12; }
  .port .signal .pulse { --weight: 2; --span: 10; --lead: 7; }
  .port .signal .tail { --weight: 2; --span: 17; --lead: 0; }
  .port .signal .halo { --weight: 9; --span: 7; --lead: 10; }
  @keyframes transmit {
    0% { opacity: 0; stroke-dashoffset: var(--entry); }
    .55%, 6.8% { opacity: var(--alpha); }
    7%, 100% { opacity: 0; stroke-dashoffset: var(--stop); }
  }
  @keyframes arrive {
    0%, 6.8% { opacity: 0; }
    7%, 7.5% { opacity: 1; }
    9.15%, 100% { opacity: 0; }
  }
}
@media (prefers-color-scheme: dark) {
  .tracks { --signal: oklch(80% .14 calc(var(--hue) + 29)); --head: oklch(96% .04 calc(var(--hue) + 30)); }
}
/* A 72-unit port stops scaling at 54px. Subtract its 17-unit trail from the
   5000-unit lead to start the tip at the edge, then account for the outer margin. */
@media (min-width: 57.01rem) {
  .port.tracks { --entry: max(-4983px, calc(-5055px + max(4.5vw, 50vw - 37rem) / .75)); }
}
@media (min-width: 82rem) {
  :is(.inlet, .return) { --entry: -4770; }
}
@media (min-width: 95rem) {
  :is(.inlet, .return) { --entry: -4570; }
}
@media (min-width: 126rem) {
  :is(.inlet, .return) { --entry: -4150; }
}
@media (max-width: 47rem) {
  .port .signal { display: none; }
  :is(.inlet, .return) { --entry: -4920; }
}
@media (min-width: 48rem) and (max-width: 57rem) {
  :is(.inlet, .return) { --entry: -4790; }
  .port.tracks { --entry: max(-4983px, calc(-5055px + (50vw - 21rem) / .75)); }
}
`;

/** Row numbers namespace SVG references even when a page repeats the same edge. */
export const circuits = {
  styles: STYLES,
  header: circuit("mast", MAST),
  footer: circuit("base", BASE),
  divider(position) {
    return circuit(`row-${position}`, position % 2 ? RIGHT : LEFT);
  },
};
