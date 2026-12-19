// Desktop side gutters: asymmetric motherboard-style PCB buses matching rolane's mockup.
// Left side continues the banner's paired vertical drop into a wide lower-left fan; right
// side counterbalances with upper-right diagonals, a mid-right horizontal bus, and a lower
// return trace. All segments are strict 0/45/90 degrees and project outward in narrow spaces.

// Keep browser code as a source literal because Wrangler rewrites JS functions when bundling.
const gutterSource = `function renderGutters() {
  const ns = "http://www.w3.org/2000/svg";
  const motion = matchMedia("(prefers-reduced-motion: no-preference)");
  const frame = document.querySelector(".frame");
  const leftSvg = document.querySelector(".gutter-left");
  const rightSvg = document.querySelector(".gutter-right");
  if (!frame || !leftSvg || !rightSvg) return;

  const minGutterWidth = 36;
  const rootGap = 10;
  const cycle = { duration: 14000, iterations: Infinity, easing: "linear" };
  const travelShare = 0.28;
  const maxPulseOpacity = 0.56;

  // Route with strict 0/45/90-degree segments, always leaving x0 outward (never vertically along x0).
  function route45(x0, y0, x1, y1, bias = 0.35) {
    const r = v => Math.round(v * 10) / 10;
    x0 = r(x0); y0 = r(y0); x1 = r(x1); y1 = r(y1);
    const dx = r(x1 - x0), dy = r(y1 - y0);
    const adx = Math.abs(dx), ady = Math.abs(dy);
    if (adx < 0.05 || ady < 0.05) return [[x0, y0], [x1, y1]];
    const sx = Math.sign(dx), sy = Math.sign(dy);
    if (adx >= ady) {
      const rawLead = (adx - ady) * bias;
      const lead = rawLead > 0.5 ? r(rawLead) : 0;
      const pts = [[x0, y0]];
      if (lead > 0) pts.push([r(x0 + sx * lead), y0]);
      const diagX = r(x0 + sx * (lead + ady));
      pts.push([diagX, y1]);
      if (Math.abs(x1 - diagX) > 0.5) pts.push([x1, y1]);
      return pts;
    }
    const pts = [[x0, y0]];
    const diagY = r(y0 + sy * adx);
    pts.push([x1, diagY]);
    if (Math.abs(y1 - diagY) > 0.5) pts.push([x1, y1]);
    return pts;
  }

  // Exact 45-degree polyline from explicit turns (verifies every segment stays 0/45/90 deg).
  function poly(pts) {
    const r = v => Math.round(v * 10) / 10;
    return pts.map(([x, y]) => [r(x), r(y)]);
  }

  function pulseFrames(points, phase) {
    const segs = [];
    let total = 0;
    for (let i = 1; i < points.length; i++) {
      const len = Math.hypot(points[i][0] - points[i - 1][0], points[i][1] - points[i - 1][1]);
      segs.push(len);
      total += len;
    }
    if (total < 1) return null;
    const start = phase;
    const end = phase + travelShare;
    const frames = [];
    const at = (offset, x, y, opacity) => ({
      offset, opacity, transform: \`translate(\${x.toFixed(1)}px,\${y.toFixed(1)}px)\`
    });
    if (start > 0) frames.push(at(0, points[0][0], points[0][1], 0));
    frames.push(at(start, points[0][0], points[0][1], 0));
    let walked = 0;
    for (let i = 1; i < points.length; i++) {
      walked += segs[i - 1];
      const offset = start + (walked / total) * travelShare;
      frames.push(at(offset, points[i][0], points[i][1], i === points.length - 1 ? 0 : maxPulseOpacity));
    }
    if (end < 1) frames.push(at(1, points.at(-1)[0], points.at(-1)[1], 0));
    return frames;
  }

  function makeBuilder(wires, nodes, pulses) {
    const wireToken = tier => tier === "inner" ? "var(--wire-inner)"
      : tier === "mid" ? "var(--wire-mid)" : "var(--wire-outer)";
    return {
      wire(pts, tier = "inner", animate = false, alt = false) {
        const coords = pts.map(p => \`\${p[0].toFixed(1)},\${p[1].toFixed(1)}\`).join(" ");
        wires.push(\`<polyline fill="none" stroke="\${wireToken(tier)}" stroke-width="1" stroke-linecap="round" stroke-linejoin="round" points="\${coords}"/>\`);
        if (animate) pulses.push({ points: pts, alt });
      },
      via(x, y, r = 2.5) {
        nodes.push(\`<circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="\${r}" fill="var(--knockout)" stroke="var(--node-accent)" stroke-width="1.15"/>\`);
      },
      pin(x, y) {
        nodes.push(\`<circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="1.45" fill="var(--node-accent)"/>\`);
      },
      root(x, y) {
        nodes.push(\`<circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="2.25" fill="var(--knockout)" stroke="var(--node-accent)" stroke-width="1.15"/><circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="0.85" fill="var(--node-accent)"/>\`);
      }
    };
  }

  function drawLeft(svg, rowRects, frameTop, frameHeight, inletRect) {
    svg.replaceChildren();
    const rect = svg.getBoundingClientRect();
    const width = rect.width;
    if (width < minGutterWidth || !rowRects.length) return;
    svg.setAttribute("viewBox", \`0 0 \${width} \${frameHeight}\`);

    const rootX = width - rootGap;
    const span = Math.max(width, 520);
    const xOut = frac => Math.round(rootX - span * frac);
    const rowAt = idx => rowRects[Math.min(idx, rowRects.length - 1)];
    const rowY = (idx, frac) => Math.round(rowAt(idx).top - frameTop + rowAt(idx).height * frac);

    const wires = [], nodes = [], pulses = [];
    const b = makeBuilder(wires, nodes, pulses);

    // 1. Continuous paired vertical conduit descending from the banner bracket's bottom edge.
    const dropTop = inletRect && inletRect.height > 10 ? Math.max(0, Math.round(inletRect.bottom - frameTop)) : Math.max(0, rowY(0, 0) - 44);
    const scale = inletRect && inletRect.height > 10 ? inletRect.height / 220 : 1;
    const dropX1 = inletRect && inletRect.height > 10 ? Math.round(inletRect.left - rect.left + 14 * scale) : xOut(0.18);
    const dropX2 = inletRect && inletRect.height > 10 ? Math.round(inletRect.left - rect.left + 24 * scale) : dropX1 + 10;
    const bendY = rowY(0, 0.78);
    const fanMidY = rowY(1, 0.30);
    const d1 = Math.max(18, Math.round((fanMidY - bendY) * 0.45));

    b.wire(poly([[dropX1, dropTop], [dropX1, bendY], [dropX1 - d1, bendY + d1], [dropX1 - d1, fanMidY + 56], [dropX1 - d1 - 42, fanMidY + 98], [xOut(0.76), fanMidY + 98]]), "inner", true, false);
    b.wire(poly([[dropX2, dropTop], [dropX2, bendY - 6], [dropX2 - d1, bendY - 6 + d1], [dropX2 - d1, fanMidY + 46], [dropX2 - d1 - 36, fanMidY + 82], [xOut(0.68), fanMidY + 82]]), "mid", false);
    b.via(xOut(0.76), fanMidY + 98);
    b.pin(xOut(0.68), fanMidY + 82);

    // Quiet upper-left spur branching up-left from the conduit near How it works.
    const uSpurY = rowY(0, 0.92);
    b.wire(route45(dropX1 - d1, uSpurY, xOut(0.56), uSpurY - 48, 0.25), "outer", false);
    b.via(xOut(0.56), uSpurY - 48, 2.2);

    // 2. Dense lower-left motherboard bus fanning out beside Install & Supported targets.
    const busY = rowY(1, 0.68);
    const lanes = [
      { dy: -16, out: 0.72, endY: busY - 64, tier: "inner", anim: true, alt: true },
      { dy: -6,  out: 0.84, endY: busY - 22, tier: "inner", anim: true, alt: false },
      { dy: 4,   out: 0.88, endY: busY + 18, tier: "mid",   anim: false },
      { dy: 14,  out: 0.78, endY: busY + 58, tier: "inner", anim: true, alt: false },
      { dy: 24,  out: 0.62, endY: busY + 96, tier: "mid",   anim: false }
    ];
    lanes.forEach((lane, i) => {
      const y0 = busY + lane.dy;
      const pts = route45(rootX, y0, xOut(lane.out), lane.endY, 0.34 + i * 0.03);
      b.wire(pts, lane.tier, lane.anim, lane.alt);
      b.root(rootX, y0);
      if (i % 2 === 0) b.via(xOut(lane.out), lane.endY);
      else b.pin(xOut(lane.out), lane.endY);
    });

    // Secondary outer fan-out branches splitting off the mid-lower bus.
    const splitX = xOut(0.36);
    b.wire(route45(splitX, busY - 22, xOut(0.64), busY - 94, 0.25), "outer", false);
    b.via(splitX, busY - 22, 2.0);
    b.pin(xOut(0.64), busY - 94);

    // 3. Stepped lower-left drop beside Supported targets / footer.
    const footY = rowY(2, 0.36);
    b.wire(route45(rootX, footY, xOut(0.46), Math.min(frameHeight - 28, footY + 72), 0.32), "inner", true, true);
    b.wire(route45(rootX, footY + 10, xOut(0.30), Math.min(frameHeight - 18, footY + 58), 0.38), "mid", false);
    b.root(rootX, footY);
    b.root(rootX, footY + 10);
    b.via(xOut(0.46), Math.min(frameHeight - 28, footY + 72));
    b.pin(xOut(0.30), Math.min(frameHeight - 18, footY + 58));

    mountSide(svg, wires, nodes, pulses, true);
  }

  function drawRight(svg, rowRects, frameTop, frameHeight) {
    svg.replaceChildren();
    const width = svg.getBoundingClientRect().width;
    if (width < minGutterWidth || !rowRects.length) return;
    svg.setAttribute("viewBox", \`0 0 \${width} \${frameHeight}\`);

    const rootX = rootGap;
    const span = Math.max(width, 520);
    const xOut = frac => Math.round(rootX + span * frac);
    const rowAt = idx => rowRects[Math.min(idx, rowRects.length - 1)];
    const rowY = (idx, frac) => Math.round(rowAt(idx).top - frameTop + rowAt(idx).height * frac);

    const wires = [], nodes = [], pulses = [];
    const b = makeBuilder(wires, nodes, pulses);

    // 1. Upper-right sweeping 45-degree diagonal fan beside Role presets / badge.
    const uY = rowY(0, 0.68);
    b.wire(route45(rootX, uY, xOut(0.62), Math.max(26, rowY(0, 0.08)), 0.24), "inner", true, true);
    b.wire(route45(rootX, uY + 10, xOut(0.76), Math.max(42, rowY(0, 0.24)), 0.28), "mid", false);
    b.wire(route45(rootX, uY + 20, xOut(0.52), rowY(0, 0.44), 0.36), "inner", true, false);
    b.root(rootX, uY);
    b.root(rootX, uY + 10);
    b.root(rootX, uY + 20);
    b.via(xOut(0.62), Math.max(26, rowY(0, 0.08)));
    b.pin(xOut(0.76), Math.max(42, rowY(0, 0.24)));
    b.via(xOut(0.52), rowY(0, 0.44), 2.1);

    // Upper-right outer spur angling up-right.
    b.wire(route45(xOut(0.32), rowY(0, 0.36), xOut(0.48), Math.max(18, rowY(0, 0.02)), 0.2), "outer", false);
    b.pin(xOut(0.48), Math.max(18, rowY(0, 0.02)));

    // 2. Dense mid-right horizontal motherboard bus beside Quick start.
    const mY = rowY(1, 0.22);
    const lanes = [
      { dy: -12, out: 0.78, endY: mY - 38, tier: "inner", anim: true, alt: false },
      { dy: -2,  out: 0.86, endY: mY - 2,  tier: "inner", anim: true, alt: true },
      { dy: 8,   out: 0.82, endY: mY + 34, tier: "mid",   anim: false },
      { dy: 18,  out: 0.72, endY: mY + 72, tier: "inner", anim: true, alt: false },
      { dy: 28,  out: 0.56, endY: mY + 108, tier: "outer", anim: false }
    ];
    lanes.forEach((lane, i) => {
      const y0 = mY + lane.dy;
      const pts = route45(rootX, y0, xOut(lane.out), lane.endY, 0.38 - i * 0.02);
      b.wire(pts, lane.tier, lane.anim, lane.alt);
      b.root(rootX, y0);
      if (i % 2 === 0) b.via(xOut(lane.out), lane.endY);
      else b.pin(xOut(lane.out), lane.endY);
    });

    // Branching spur off the mid-right bus.
    b.wire(route45(xOut(0.42), mY + 34, xOut(0.68), mY + 128, 0.25), "mid", false);
    b.via(xOut(0.42), mY + 34, 2.0);
    b.via(xOut(0.68), mY + 128, 2.2);

    // 3. Lower-right sweeping return cradle beside Platform notes / footer.
    const lY = rowY(2, 0.34);
    const botY = Math.min(frameHeight - 22, rowY(2, 0.96));
    b.wire(route45(rootX, lY, xOut(0.54), botY - 24, 0.34), "inner", true, true);
    b.wire(route45(rootX, lY + 12, xOut(0.40), botY - 8, 0.42), "mid", false);
    b.root(rootX, lY);
    b.root(rootX, lY + 12);
    b.via(xOut(0.54), botY - 24);
    b.pin(xOut(0.40), botY - 8);

    mountSide(svg, wires, nodes, pulses, false);
  }

  function mountSide(svg, wires, nodes, pulses, isLeft) {
    const layer = document.createElementNS(ns, "g");
    layer.innerHTML = \`<g class="connectors">\${wires.join("")}</g><g class="connector-nodes">\${nodes.join("")}</g>\`;
    svg.append(layer);

    if (!motion.matches) return;
    const sideOffset = isLeft ? 0 : 0.37;
    pulses.forEach((spec, idx) => {
      const phase = (sideOffset + idx * 0.17) % (1 - travelShare);
      const frames = pulseFrames(spec.points, phase);
      if (!frames) return;
      const pulse = document.createElementNS(ns, "g");
      pulse.style.color = spec.alt ? "var(--pulse-alt)" : "var(--pulse-main)";
      pulse.style.opacity = "0";
      pulse.innerHTML = '<circle r="3.6" fill="currentColor" opacity=".22"/><circle r="1.35" fill="currentColor"/>';
      svg.append(pulse);
      const anim = pulse.animate(frames, cycle);
      anim.startTime = 0;
    });
  }

  function redraw() {
    const frameRect = frame.getBoundingClientRect();
    const rowRects = [...document.querySelectorAll(".row")].map(el => el.getBoundingClientRect());
    const inlet = document.querySelector(".spread .inlet");
    const inletRect = inlet ? inlet.getBoundingClientRect() : null;
    drawLeft(leftSvg, rowRects, frameRect.top, frameRect.height, inletRect);
    drawRight(rightSvg, rowRects, frameRect.top, frameRect.height);
  }

  new ResizeObserver(redraw).observe(frame);
  window.addEventListener("resize", redraw);
  motion.addEventListener("change", redraw);
  redraw();
}`;

const STYLES = `
.frame { position: relative; overflow: clip; }
.gutters {
  position: absolute; inset: 0; pointer-events: none; overflow: hidden;
  --knockout: var(--page);
  --wash: light-dark(oklch(55% 0.14 var(--hue) / 0.02), oklch(64% 0.14 var(--hue) / 0.028));
  --wire-inner: light-dark(oklch(48% 0.13 var(--hue) / 0.44), oklch(74% 0.11 var(--hue) / 0.48));
  --wire-mid: light-dark(oklch(48% 0.12 var(--hue) / 0.32), oklch(68% 0.10 var(--hue) / 0.34));
  --wire-outer: light-dark(oklch(48% 0.10 var(--hue) / 0.20), oklch(62% 0.09 var(--hue) / 0.22));
  --node-accent: light-dark(oklch(46% 0.13 var(--hue)), oklch(80% 0.10 var(--hue)));
  --node-glow: light-dark(oklch(48% 0.14 var(--hue) / 0.30), oklch(78% 0.14 var(--hue) / 0.44));
  --pulse-main: light-dark(oklch(52% 0.20 calc(var(--hue) + 20)), oklch(84% 0.14 calc(var(--hue) + 20)));
  --pulse-alt: light-dark(oklch(56% 0.16 var(--hue)), oklch(90% 0.08 var(--hue)));
}
.gutter-art {
  position: absolute; top: 0; bottom: 0; height: 100%;
  width: calc(50% - min(45.5%, 37rem)); overflow: visible;
}
.gutter-left {
  left: 0;
  background: radial-gradient(ellipse 46% 26% at 68% 66%, var(--wash) 0%, transparent 100%);
  mask-image: linear-gradient(to left, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 48%, rgb(0 0 0 / 0.58) 68%, rgb(0 0 0 / 0.22) 84%, transparent 98%);
}
.gutter-right {
  right: 0;
  background: radial-gradient(ellipse 46% 28% at 32% 48%, var(--wash) 0%, transparent 100%);
  mask-image: linear-gradient(to right, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 48%, rgb(0 0 0 / 0.58) 68%, rgb(0 0 0 / 0.22) 84%, transparent 98%);
}
.connector-nodes { filter: drop-shadow(0 0 1.6px var(--node-glow)); }
@media (max-width: 96rem) {
  .gutter-left {
    mask-image: linear-gradient(to left, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 62%, rgb(0 0 0 / 0.42) 84%, transparent 100%);
  }
  .gutter-right {
    mask-image: linear-gradient(to right, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 62%, rgb(0 0 0 / 0.42) 84%, transparent 100%);
  }
}
@media (max-width: 64rem) { .gutters { display: none; } }
@media print { .gutters { display: none; } }
`;

export const gutters = {
  styles: STYLES,
  markup: `<div class="gutters" aria-hidden="true"><svg class="gutter-art gutter-left"></svg><svg class="gutter-art gutter-right"></svg></div>`,
  script: `<script>${gutterSource}\nrenderGutters();</script>`,
};
