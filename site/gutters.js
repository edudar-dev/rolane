// Desktop side gutters: pure PCB trace networks in the page's OKLCH hue with ambient
// radial washes, paired 0/45/90-degree buses anchored to .row bounds via ResizeObserver,
// knockout glow vias, Rolane horizontal fade mask, and staggered pulses.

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
  const cycle = { duration: 12000, iterations: Infinity, easing: "linear" };
  const travelShare = 0.26;
  const maxPulseOpacity = 0.56;

  // Prefer horizontal -> 45-degree diagonal -> horizontal PCB routing; never tread vertically at x0.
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

  function drawSide(svg, isLeft, rowRects, frameTop, frameHeight) {
    svg.replaceChildren();
    const { width } = svg.getBoundingClientRect();
    if (width < minGutterWidth || !rowRects.length) return;
    svg.setAttribute("viewBox", \`0 0 \${width} \${frameHeight}\`);

    const edgeX = isLeft ? width : 0;
    const outward = isLeft ? -1 : 1;
    const rootX = edgeX + outward * rootGap;
    const span = Math.max(width, 480);
    const xAt = frac => rootX + outward * Math.round(span * frac);
    const rowAt = idx => rowRects[Math.min(idx, rowRects.length - 1)];
    const rowY = (idx, frac) => Math.round(rowAt(idx).top - frameTop + rowAt(idx).height * frac);

    const wires = [];
    const nodes = [];
    const pulses = [];
    const wireToken = tier => tier === "inner" ? "var(--wire-inner)"
      : tier === "mid" ? "var(--wire-mid)" : "var(--wire-outer)";

    const addWire = (pts, tier = "inner", animate = true, alt = false) => {
      const coords = pts.map(p => \`\${p[0].toFixed(1)},\${p[1].toFixed(1)}\`).join(" ");
      wires.push(\`<polyline fill="none" stroke="\${wireToken(tier)}" stroke-width="1" stroke-linecap="round" stroke-linejoin="round" points="\${coords}"/>\`);
      if (animate) pulses.push({ points: pts, alt });
    };
    const addRoot = (x, y) => {
      nodes.push(\`<circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="2.25" fill="var(--knockout)" stroke="var(--node-accent)" stroke-width="1.15"/><circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="0.85" fill="var(--node-accent)"/>\`);
    };
    const addFork = (x, y) => {
      nodes.push(\`<circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="2" fill="var(--knockout)" stroke="var(--node-accent)" stroke-width="1.1"/>\`);
    };
    const addVia = (x, y) => {
      nodes.push(\`<circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="2.2" fill="var(--knockout)" stroke="var(--node-accent)" stroke-width="1.1"/><circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="0.85" fill="var(--node-accent)"/>\`);
    };

    // Anchor paired PCB buses along each row, fanning outward at 0/45/90 degrees.
    const y0 = rowY(0, isLeft ? 0.16 : 0.22);
    const y1 = rowY(0, isLeft ? 0.62 : 0.72);
    const y2 = rowY(1, isLeft ? 0.24 : 0.18);
    const y3 = rowY(1, isLeft ? 0.72 : 0.64);
    const y4 = rowY(2, isLeft ? 0.42 : 0.36);

    const j0 = [xAt(0.26), rowY(0, 0.38)];
    const j1 = [xAt(0.48), rowY(0, 0.76)];
    const j2 = [xAt(0.24), rowY(1, 0.08)];
    const j3 = [xAt(0.46), rowY(1, 0.50)];
    const j4 = [xAt(0.28), rowY(1, 0.90)];

    // Upper paired bus + outer spur.
    addWire(route45(rootX, y0, j0[0], j0[1], 0.4), "inner", true, false);
    addWire(route45(rootX, y0 + 9, j0[0] + outward * 9, j0[1] + 9, 0.38), "inner", false);
    addRoot(rootX, y0);
    addRoot(rootX, y0 + 9);
    const uTip = [xAt(0.68), Math.max(24, y0 - 46)];
    addWire(route45(j0[0], j0[1], uTip[0], uTip[1], 0.25), "outer", true, true);
    addFork(j0[0], j0[1]);
    addVia(uTip[0], uTip[1]);

    // Mid-upper bus + sweeping 45-degree spine.
    addWire(route45(rootX, y1, j1[0], j1[1], 0.32), "inner", true, true);
    addWire(route45(j0[0], j0[1], j1[0], j1[1], 0.22), "mid", false);
    addWire(route45(j1[0], j1[1], j2[0], j2[1], 0.22), "mid", true, false);
    addRoot(rootX, y1);
    addFork(j1[0], j1[1]);
    addFork(j2[0], j2[1]);

    // Middle paired 3-lane fan beside Install / Quick start.
    addWire(route45(rootX, y2, j2[0], y2 + 24, 0.42), "inner", true, false);
    addWire(route45(rootX, y2 + 9, xAt(0.36), y2 + 44, 0.42), "inner", false);
    addWire(route45(rootX, y2 + 18, xAt(0.56), y2 + 76, 0.36), "mid", true, true);
    addRoot(rootX, y2);
    addRoot(rootX, y2 + 9);
    addRoot(rootX, y2 + 18);
    addVia(xAt(0.56), y2 + 76);

    // Lower spine + outward fan.
    addWire(route45(j2[0], j2[1], j3[0], j3[1], 0.25), "mid", true, false);
    addWire(route45(j3[0], j3[1], j4[0], j4[1], 0.25), "mid", false);
    const mTip = [xAt(0.72), j3[1] + 34];
    addWire(route45(j3[0], j3[1], mTip[0], mTip[1], 0.3), "outer", true, true);
    addFork(j3[0], j3[1]);
    addFork(j4[0], j4[1]);
    addVia(mTip[0], mTip[1]);

    // Lower-row anchor + paired outward return near Platforms / footer.
    addWire(route45(rootX, y3, j4[0], j4[1], 0.38), "inner", true, false);
    addRoot(rootX, y3);
    const bTip = [xAt(0.62), Math.min(frameHeight - 24, y4 + 54)];
    addWire(route45(rootX, y4, bTip[0], bTip[1], 0.36), "inner", true, true);
    addWire(route45(rootX, y4 + 9, xAt(0.44), Math.min(frameHeight - 16, y4 + 38), 0.4), "mid", false);
    addRoot(rootX, y4);
    addRoot(rootX, y4 + 9);
    addVia(bTip[0], bTip[1]);

    const layer = document.createElementNS(ns, "g");
    layer.innerHTML = \`<g class="connectors">\${wires.join("")}</g><g class="connector-nodes">\${nodes.join("")}</g>\`;
    svg.append(layer);

    if (!motion.matches) return;
    const sideOffset = isLeft ? 0 : 0.37;
    pulses.forEach((spec, idx) => {
      const phase = (sideOffset + idx * 0.19) % (1 - travelShare);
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
    drawSide(leftSvg, true, rowRects, frameRect.top, frameRect.height);
    drawSide(rightSvg, false, rowRects, frameRect.top, frameRect.height);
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
  --wash: light-dark(oklch(55% 0.14 var(--hue) / 0.025), oklch(65% 0.14 var(--hue) / 0.035));
  --wire-inner: light-dark(oklch(48% 0.13 var(--hue) / 0.42), oklch(74% 0.11 var(--hue) / 0.44));
  --wire-mid: light-dark(oklch(48% 0.12 var(--hue) / 0.30), oklch(68% 0.10 var(--hue) / 0.32));
  --wire-outer: light-dark(oklch(48% 0.10 var(--hue) / 0.18), oklch(62% 0.09 var(--hue) / 0.19));
  --node-accent: light-dark(oklch(46% 0.13 var(--hue)), oklch(80% 0.10 var(--hue)));
  --node-glow: light-dark(oklch(48% 0.14 var(--hue) / 0.30), oklch(78% 0.14 var(--hue) / 0.42));
  --pulse-main: light-dark(oklch(52% 0.20 calc(var(--hue) + 20)), oklch(84% 0.14 calc(var(--hue) + 20)));
  --pulse-alt: light-dark(oklch(56% 0.16 var(--hue)), oklch(90% 0.08 var(--hue)));
}
.gutter-art {
  position: absolute; top: 0; bottom: 0; height: 100%;
  width: calc(50% - min(45.5%, 37rem)); overflow: visible;
}
.gutter-left {
  left: 0;
  background:
    radial-gradient(ellipse 36% 18% at 78% 24%, var(--wash) 0%, transparent 100%),
    radial-gradient(ellipse 34% 18% at 74% 58%, var(--wash) 0%, transparent 100%),
    radial-gradient(ellipse 30% 16% at 70% 84%, var(--wash) 0%, transparent 100%);
  mask-image: linear-gradient(to left, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 32%, rgb(0 0 0 / 0.22) 56%, rgb(0 0 0 / 0.04) 76%, transparent 90%);
}
.gutter-right {
  right: 0;
  background:
    radial-gradient(ellipse 36% 18% at 22% 24%, var(--wash) 0%, transparent 100%),
    radial-gradient(ellipse 34% 18% at 26% 58%, var(--wash) 0%, transparent 100%),
    radial-gradient(ellipse 30% 16% at 30% 84%, var(--wash) 0%, transparent 100%);
  mask-image: linear-gradient(to right, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 32%, rgb(0 0 0 / 0.22) 56%, rgb(0 0 0 / 0.04) 76%, transparent 90%);
}
.connector-nodes { filter: drop-shadow(0 0 1.6px var(--node-glow)); }
@media (max-width: 96rem) {
  .gutter-left {
    mask-image: linear-gradient(to left, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 55%, rgb(0 0 0 / 0.35) 82%, transparent 100%);
  }
  .gutter-right {
    mask-image: linear-gradient(to right, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 55%, rgb(0 0 0 / 0.35) 82%, transparent 100%);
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
