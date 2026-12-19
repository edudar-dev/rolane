// Banner PCB trace: 45-degree paired traces with circular knockout vias and pure-CSS pulses.
const MAST = {
  placement: "inlet", box: "0 0 320 60", weight: 1.15, trail: 34,
  wires: [
    { color: "link", delay: 8.5, points: [[0, 14], [96, 14], [110, 28], [218, 28], [226, 20], [268, 20]] },
    { color: "brand", delay: 0.72, points: [[0, 24], [88, 24], [102, 38], [224, 38], [234, 28], [302, 28]] },
    { color: "track", delay: 16.7, points: [[0, 38], [64, 38], [76, 50], [174, 50], [184, 40], [236, 40]] },
  ],
};

function circuit(name, edge) {
  const wires = edge.wires.map((wire, i) => trace(`wire-${name}-${i}`, edge, wire));
  return `<svg class="edge tracks ${edge.placement}" viewBox="${edge.box}"
  aria-hidden="true">${wires.join("\n")}</svg>`;
}

function trace(id, { weight, trail }, { color, points, delay }) {
  let [padX, padY] = points[0];
  let length = 0;
  let path = `M${padX} ${padY}`;
  // Measure the same segments used for drawing so the signal always stops at the pad.
  for (let i = 1; i < points.length; i++) {
    const [x, y] = points[i];
    length += Math.hypot(x - padX, y - padY);
    path += `L${x} ${y}`;
    padX = x;
    padY = y;
  }
  const stop = (length - trail).toFixed(1);
  return `<path id="${id}" d="${path}" fill="none"
  stroke="var(--wire-color, var(--${color}))" stroke-width="var(--weight, ${weight})" stroke-linecap="round" stroke-linejoin="round"/>
<g class="pad" transform="translate(${padX} ${padY})">
  <circle r="2.8" fill="var(--page)" stroke="var(--${color})" stroke-width="1.15"/>
  <circle r="1.0" fill="var(--${color})"/>
</g>
<g class="signal" style="--delay:${delay}s; --stop:-${stop}">
  <use class="tail" href="#${id}"/><use class="pulse" href="#${id}"/>
  <use class="halo" href="#${id}"/><use class="tip" href="#${id}"/>
  <g class="landing" transform="translate(${padX} ${padY})">
    <circle r="5.6" opacity=".18"/>
    <circle r="2.8"/>
    <circle r="1.05" fill="var(--head)"/>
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
@media print {
  .edge, header:before { display: none; }
}
.signal { display: none; }
@media screen and (prefers-reduced-motion: no-preference) {
  .tracks {
    --signal: oklch(53% .215 calc(var(--hue) + 32)); --head: oklch(47% .19 calc(var(--hue) + 12));
    --entry: 34;
  }
  .signal { display: inline; --cycle: 24s; }
  .signal use, .landing {
    opacity: 0; animation: transmit var(--cycle) linear var(--delay) infinite;
  }
  .signal use { --wire-color: var(--signal); stroke-dasharray: 0 var(--lead) var(--span) 8000; }
  .inlet .signal .tail { --lead: 0; --span: 34; --weight: 1.3; --alpha: .32; }
  .inlet .signal .pulse { --lead: 18; --span: 16; --weight: 1.5; --alpha: .85; }
  .inlet .signal .halo { --lead: 25; --span: 9; --weight: 4.5; --alpha: .18; }
  .inlet .signal .tip { --lead: 29; --span: 5; --weight: 2.4; --alpha: 1; --wire-color: var(--head); }
  .landing { animation-name: arrive; fill: var(--signal); }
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
`;

export const circuits = {
  styles: STYLES,
  header: circuit("mast", MAST),
};
