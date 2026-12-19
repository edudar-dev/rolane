// A trace enters from the edge and follows alternating horizontal and vertical
// segments to its terminal. Positions are absolute SVG coordinates.
const OFFSCREEN_LEAD = 5000;

const MAST = {
  placement: "inlet", box: "0 0 320 60", weight: 1.15, trail: 34, smooth: true,
  wires: [
    { color: "link", delay: 8.5, points: [[0, 14], [96, 14], [110, 28], [218, 28], [226, 20], [268, 20]] },
    { color: "brand", delay: 0.72, points: [[0, 24], [88, 24], [102, 38], [224, 38], [234, 28], [302, 28]] },
    { color: "track", delay: 16.7, points: [[0, 38], [64, 38], [76, 50], [174, 50], [184, 40], [236, 40]] },
  ],
};
const BASE = {
  placement: "return", box: "0 0 246 66", weight: 3, trail: 38,
  startX: 246 + OFFSCREEN_LEAD,
  wires: [
    { color: "link", delay: 1.42, y: 10, turns: [186, 16, 180, 22, 160, 16, 154, 10, 140, 16, 134, 22, 72] },
    { color: "brand", delay: 10.3, y: 29, turns: [214, 36, 207, 43, 126, 49, 119, 55, 15] },
    { color: "track", delay: 17.8, y: 53, turns: [196, 61, 188, 55, 167] },
  ],
};
const RIGHT = {
  placement: "port", box: "0 -50 72 100", weight: 2, trail: 17,
  startX: 72 + OFFSCREEN_LEAD,
  wires: [
    { color: "link", delay: 18.9, y: 9, turns: [49, 0, 4] },
    { color: "brand", delay: 4.1, y: -9, turns: [61, -30, 24] },
    { color: "track", delay: 11.3, y: 34, turns: [66, 27, 60, 21, 32, 15, 17] },
  ],
};
const LEFT = {
  placement: "port reverse", box: "0 -50 72 100", weight: 2, trail: 17,
  startX: 0 - OFFSCREEN_LEAD,
  wires: [
    { color: "link", delay: 13.9, y: -14, turns: [13, -7, 20, 0, 68] },
    { color: "track", delay: 21.2, y: -38, turns: [26, -26, 33, -19, 40, -13, 54] },
    { color: "brand", delay: 6.2, y: 11, turns: [12, 18, 19, 25, 26, 32, 33, 39, 42] },
  ],
};

function circuit(name, edge) {
  const wires = edge.wires.map((wire, i) => trace(`wire-${name}-${i}`, edge, wire));
  const rendering = edge.smooth ? "" : ' shape-rendering="crispEdges"';
  return `<svg class="edge tracks ${edge.placement}" viewBox="${edge.box}"
  aria-hidden="true"${rendering}>${wires.join("\n")}</svg>`;
}

function trace(id, { startX, weight, trail, smooth }, { color, y, turns, points, delay }) {
  let padX = startX;
  let padY = y;
  let length = 0;
  let path = "";
  // Measure the same segments used for drawing so the signal always stops at the pad.
  if (points) {
    [padX, padY] = points[0];
    path = `M${padX} ${padY}`;
    for (let i = 1; i < points.length; i++) {
      const [x, nextY] = points[i];
      length += Math.hypot(x - padX, nextY - padY);
      path += `L${x} ${nextY}`;
      padX = x;
      padY = nextY;
    }
  } else {
    path = `M${startX} ${y}`;
    turns.forEach((coordinate, index) => {
      if (index % 2 === 0) {
        length += Math.abs(coordinate - padX);
        padX = coordinate;
        path += `H${coordinate}`;
      } else {
        length += Math.abs(coordinate - padY);
        padY = coordinate;
        path += `V${coordinate}`;
      }
    });
  }
  const strokeCaps = smooth ? ' stroke-linecap="round" stroke-linejoin="round"' : "";
  const pad = smooth
    ? `<circle r="2.8" fill="var(--page)" stroke="var(--${color})" stroke-width="1.15"/>
  <circle r="1.0" fill="var(--${color})"/>`
    : `<rect x="-5" y="-5" width="11" height="11" fill="var(--${color})"/>
  <rect x="-2" y="-2" width="5" height="5" fill="var(--page)"/>`;
  const landing = smooth
    ? `<circle r="5.6" opacity=".18"/>
    <circle r="2.8"/>
    <circle r="1.05" fill="var(--head)"/>`
    : `<rect x="-8" y="-8" width="17" height="17" opacity=".16"/>
    <rect x="-5" y="-5" width="11" height="11"/>
    <rect x="-2" y="-2" width="5" height="5" fill="var(--head)"/>`;
  const stop = (length - trail).toFixed(1);
  return `<path id="${id}" d="${path}" fill="none"
  stroke="var(--wire-color, var(--${color}))" stroke-width="var(--weight, ${weight})"${strokeCaps}/>
<g class="pad" transform="translate(${padX} ${padY})">
  ${pad}
</g>
<g class="signal" style="--delay:${delay}s; --stop:-${stop}">
  <use class="tail" href="#${id}"/><use class="pulse" href="#${id}"/>
  <use class="halo" href="#${id}"/><use class="tip" href="#${id}"/>
  <g class="landing" transform="translate(${padX} ${padY})">
    ${landing}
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
.inlet {
  left: 0; bottom: calc(100% + 6px); height: calc(var(--mascot) * .414); width: auto;
  --node-glow: light-dark(oklch(50% .14 var(--hue) / .28), oklch(78% .14 var(--hue) / .42));
  mask-image: linear-gradient(to left, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 32%, rgb(0 0 0 / 0.22) 56%, rgb(0 0 0 / 0.04) 76%, transparent 90%);
}
.inlet .pad { filter: drop-shadow(0 0 1.8px var(--node-glow)); }
@media (prefers-color-scheme: dark) {
  .frame { --track: oklch(56% .105 var(--hue)); }
  .tracks { --brand: oklch(68% .13 var(--hue)); --link: oklch(82% .07 var(--hue)); }
}
header:before {
  content: ""; height: 5px; background: var(--text); position: absolute; top: -5px; left: -100vw;
  right: -100vw;
}
.port { top: 0; right: 0; transform: translate(100%, -50%); width: min(calc(50vw - 50%), 54px); }
.port.reverse { right: auto; left: 0; transform: translate(-100%, -50%); }
@media (max-width: 47rem) {
  /* Borrow a little of the row gutter where the viewport margin is under 30px. */
  .port { width: clamp(30px, calc(50vw - 50%), 54px); right: max(0px, 30px - 5vw); }
  .port.reverse { right: auto; left: max(0px, 30px - 5vw); }
  .port > path { vector-effect: non-scaling-stroke; stroke-width: 1.25px; }
}
@media print {
  .edge, header:before { display: none; }
}
.signal { display: none; }
.return { top: .4rem; right: 0; width: clamp(10rem, 18vw, 16rem); }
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
  .inlet { --entry: 34; }
  .inlet .signal .tail { --lead: 0; --span: 34; --weight: 1.3; --alpha: .32; }
  .inlet .signal .pulse { --lead: 18; --span: 16; --weight: 1.5; --alpha: .85; }
  .inlet .signal .halo { --lead: 25; --span: 9; --weight: 4.5; --alpha: .18; }
  .inlet .signal .tip { --lead: 29; --span: 5; --weight: 2.4; --alpha: 1; --wire-color: var(--head); }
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
  .return { --entry: -4770; }
}
@media (min-width: 95rem) {
  .return { --entry: -4570; }
}
@media (min-width: 126rem) {
  .return { --entry: -4150; }
}
@media (max-width: 47rem) {
  .return { --entry: -4920; }
}
@media (min-width: 48rem) and (max-width: 57rem) {
  .return { --entry: -4790; }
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
