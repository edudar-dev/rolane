// Desktop side gutters: intricate asymmetric motherboard-style PCB traces matching
// rolane's reference mockup. Parallel mitered buses extend from row dividers and the
// banner bracket's vertical drop, branching into multi-tier 0/45/90-degree fans with
// hollow knockout vias, glowing pin dots, a wide outer fade, and staggered pulses.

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
  const maxPulseOpacity = 0.58;

  // Build exact 0/45/90-degree polylines from relative integer steps.
  function traceSteps(x0, y0, moves) {
    let x = Math.round(x0), y = Math.round(y0);
    const pts = [[x, y]];
    for (const [dx, dy] of moves) {
      x += Math.round(dx);
      y += Math.round(dy);
      pts.push([x, y]);
    }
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

  function makeBuilder(wires, nodes, pulses) {
    const strokeOf = tier => tier === "inner" ? "var(--wire-inner)"
      : tier === "mid" ? "var(--wire-mid)" : "var(--wire-outer)";
    return {
      wire(pts, tier = "inner", animate = false, alt = false) {
        const coords = pts.map(p => \`\${p[0].toFixed(1)},\${p[1].toFixed(1)}\`).join(" ");
        wires.push(\`<polyline fill="none" stroke="\${strokeOf(tier)}" stroke-width="1.05" stroke-linecap="round" stroke-linejoin="round" points="\${coords}"/>\`);
        if (animate) pulses.push({ points: pts, alt });
        return pts;
      },
      via(x, y, r = 2.6) {
        nodes.push(\`<circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="\${r}" fill="var(--knockout)" stroke="var(--node-accent)" stroke-width="1.15"/>\`);
      },
      pin(x, y, r = 1.55) {
        nodes.push(\`<circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="\${r}" fill="var(--node-accent)"/>\`);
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
    const span = Math.max(width, 540);
    const s = f => Math.round(span * f);
    const rowAt = idx => rowRects[Math.min(idx, rowRects.length - 1)];
    const rowTop = idx => Math.round(rowAt(idx).top - frameTop);
    const rowBot = idx => Math.round(rowAt(idx).bottom - frameTop);
    const rowY = (idx, f) => Math.round(rowAt(idx).top - frameTop + rowAt(idx).height * f);

    const wires = [], nodes = [], pulses = [];
    const b = makeBuilder(wires, nodes, pulses);

    // 1. Quiet upper-left: paired vertical conduit continuing the banner bracket drop.
    const hasInlet = inletRect && inletRect.height > 10;
    const dropTop = hasInlet ? Math.max(0, Math.round(inletRect.bottom - frameTop)) : Math.max(0, rowTop(0) - 44);
    const scale = hasInlet ? inletRect.height / 240 : 1;
    const dropX1 = hasInlet ? Math.round(inletRect.left - rect.left + 14 * scale) : rootX - s(0.24);
    const dropX2 = hasInlet ? Math.round(inletRect.left - rect.left + 24 * scale) : dropX1 + 10;
    const dropLen1 = Math.max(80, rowY(0, 0.86) - dropTop);
    const jog = s(0.08);
    const midDrop = Math.max(60, rowY(1, 0.42) - (dropTop + dropLen1 + jog));
    const fanDiag = s(0.11);

    const c1 = b.wire(traceSteps(dropX1, dropTop, [
      [0, dropLen1], [jog, jog], [0, midDrop], [-fanDiag, fanDiag], [-s(0.26), 0], [-s(0.07), s(0.07)], [-s(0.14), 0]
    ]), "inner", true, false);
    const c2 = b.wire(traceSteps(dropX2, dropTop, [
      [0, dropLen1 - 6], [jog, jog], [0, midDrop - 4], [-fanDiag, fanDiag], [-s(0.22), 0], [-s(0.06), -s(0.06)], [-s(0.10), 0]
    ]), "mid", false);
    b.via(...c1.at(-1));
    b.pin(...c2.at(-1));

    // Short upward-left spur branching off the conduit beside How it works / Install.
    const spurStart = c1[2];
    const u1 = b.wire(traceSteps(spurStart[0], spurStart[1] + 24, [[-s(0.08), -s(0.08)], [-s(0.14), 0], [-s(0.06), -s(0.06)]]), "outer", false);
    b.via(spurStart[0], spurStart[1] + 24, 2.0);
    b.pin(...u1.at(-1));

    // 2. Subtle mid-upper trace leaving the How it works / Install divider rule.
    const div1Y = rowTop(1);
    const d1 = b.wire(traceSteps(rootX, div1Y, [[-s(0.10), 0], [-s(0.06), -s(0.06)], [-s(0.14), 0], [-s(0.05), -s(0.05)]]), "mid", false);
    b.root(rootX, div1Y);
    b.via(...d1.at(-1), 2.3);

    // 3. Signature lower-left 4-lane parallel motherboard bus extending from Install / Platforms divider.
    const div2Y = rowTop(2);
    const b0 = b.wire(traceSteps(rootX, div2Y - 18, [[-s(0.16), 0], [-s(0.12), -s(0.12)], [-s(0.20), 0], [-s(0.09), -s(0.09)], [-s(0.14), 0]]), "inner", true, true);
    const b1 = b.wire(traceSteps(rootX, div2Y - 8,  [[-s(0.20), 0], [-s(0.10), -s(0.10)], [-s(0.24), 0], [-s(0.08), s(0.08)], [-s(0.18), 0]]), "inner", true, false);
    const b2 = b.wire(traceSteps(rootX, div2Y + 2,  [[-s(0.24), 0], [-s(0.10), s(0.10)],  [-s(0.22), 0], [-s(0.10), s(0.10)], [-s(0.16), 0]]), "mid", false);
    const b3 = b.wire(traceSteps(rootX, div2Y + 12, [[-s(0.18), 0], [-s(0.12), s(0.12)],  [-s(0.18), 0], [-s(0.09), s(0.09)], [-s(0.12), 0]]), "inner", true, false);
    [div2Y - 18, div2Y - 8, div2Y + 2, div2Y + 12].forEach(y => b.root(rootX, y));
    b.via(...b0.at(-1));
    b.pin(...b1.at(-1));
    b.via(...b2.at(-1));
    b.via(...b3.at(-1), 2.3);

    // Secondary branching spurs peeling off the lower-left bus for motherboard richness.
    const s1 = b.wire(traceSteps(b0[2][0], b0[2][1], [[-s(0.07), -s(0.07)], [0, -s(0.08)], [-s(0.06), -s(0.06)]]), "outer", false);
    b.via(...b0[2], 2.0);
    b.pin(...s1.at(-1));
    const s2 = b.wire(traceSteps(b1[2][0], b1[2][1], [[-s(0.08), -s(0.08)], [-s(0.12), 0]]), "mid", false);
    b.pin(...s2.at(-1));
    const s3 = b.wire(traceSteps(b2[2][0], b2[2][1], [[-s(0.09), s(0.09)], [-s(0.15), 0], [-s(0.06), s(0.06)]]), "outer", false);
    b.via(...b2[2], 2.0);
    b.pin(...s3.at(-1));

    // 4. Stepped lower-left drop beside Supported targets & footer.
    const fY = rowY(2, 0.52);
    const f1 = b.wire(traceSteps(rootX, fY,      [[-s(0.11), 0], [-s(0.07), s(0.07)], [0, s(0.10)], [-s(0.08), s(0.08)], [-s(0.18), 0]]), "inner", true, true);
    const f2 = b.wire(traceSteps(rootX, fY + 10, [[-s(0.08), 0], [-s(0.06), s(0.06)], [0, s(0.14)], [-s(0.06), s(0.06)]]), "mid", false);
    b.root(rootX, fY);
    b.root(rootX, fY + 10);
    b.via(...f1.at(-1));
    b.pin(...f2.at(-1));

    mountSide(svg, wires, nodes, pulses, true);
  }

  function drawRight(svg, rowRects, frameTop, frameHeight) {
    svg.replaceChildren();
    const width = svg.getBoundingClientRect().width;
    if (width < minGutterWidth || !rowRects.length) return;
    svg.setAttribute("viewBox", \`0 0 \${width} \${frameHeight}\`);

    const rootX = rootGap;
    const span = Math.max(width, 540);
    const s = f => Math.round(span * f);
    const rowAt = idx => rowRects[Math.min(idx, rowRects.length - 1)];
    const rowTop = idx => Math.round(rowAt(idx).top - frameTop);
    const rowY = (idx, f) => Math.round(rowAt(idx).top - frameTop + rowAt(idx).height * f);

    const wires = [], nodes = [], pulses = [];
    const b = makeBuilder(wires, nodes, pulses);

    // 1. Upper-right sweeping diagonal tree beside Role presets / badge.
    const uBase = rowY(0, 0.78);
    const u1 = b.wire(traceSteps(rootX, uBase - 14, [[s(0.12), 0], [s(0.14), -s(0.14)], [s(0.12), 0], [s(0.16), -s(0.16)], [s(0.10), 0]]), "inner", true, true);
    const u2 = b.wire(traceSteps(rootX, uBase - 4,  [[s(0.16), 0], [s(0.14), -s(0.14)], [s(0.16), 0], [s(0.12), -s(0.12)]]), "mid", false);
    const u3 = b.wire(traceSteps(rootX, uBase + 6,  [[s(0.20), 0], [s(0.10), -s(0.10)], [s(0.22), 0], [s(0.08), -s(0.08)]]), "inner", true, false);
    [uBase - 14, uBase - 4, uBase + 6].forEach(y => b.root(rootX, y));
    b.via(...u1.at(-1));
    b.pin(...u2.at(-1));
    b.via(...u3.at(-1), 2.3);

    // Upper-right secondary spurs reaching into the upper margin.
    const us1 = b.wire(traceSteps(u1[2][0], u1[2][1], [[s(0.08), -s(0.08)], [0, -s(0.10)], [s(0.07), -s(0.07)]]), "outer", false);
    b.via(...u1[2], 2.0);
    b.pin(...us1.at(-1));
    const us2 = b.wire(traceSteps(u3[2][0], u3[2][1], [[s(0.09), s(0.09)], [s(0.14), 0]]), "outer", false);
    b.pin(...us2.at(-1));

    // 2. Dense mid-right 4-lane motherboard bus extending from Quick start.
    const mY = rowTop(1) + 46;
    const m0 = b.wire(traceSteps(rootX, mY - 14, [[s(0.20), 0], [s(0.10), -s(0.10)], [s(0.22), 0], [s(0.09), -s(0.09)], [s(0.14), 0]]), "inner", true, false);
    const m1 = b.wire(traceSteps(rootX, mY - 4,  [[s(0.26), 0], [s(0.09), s(0.09)],  [s(0.22), 0], [s(0.08), -s(0.08)], [s(0.14), 0]]), "inner", true, true);
    const m2 = b.wire(traceSteps(rootX, mY + 6,  [[s(0.22), 0], [s(0.11), s(0.11)],  [s(0.24), 0], [s(0.09), s(0.09)],  [s(0.12), 0]]), "mid", false);
    const m3 = b.wire(traceSteps(rootX, mY + 16, [[s(0.16), 0], [s(0.13), s(0.13)],  [s(0.18), 0], [s(0.10), s(0.10)],  [s(0.12), 0]]), "inner", true, false);
    [mY - 14, mY - 4, mY + 6, mY + 16].forEach(y => b.root(rootX, y));
    b.via(...m0.at(-1));
    b.pin(...m1.at(-1));
    b.via(...m2.at(-1));
    b.via(...m3.at(-1), 2.3);

    // Mid-right branching spurs for multi-tier circuit density.
    const ms1 = b.wire(traceSteps(m1[2][0], m1[2][1], [[s(0.07), s(0.07)], [s(0.16), 0]]), "mid", false);
    b.via(...m1[2], 2.0);
    b.pin(...ms1.at(-1));
    const ms2 = b.wire(traceSteps(m3[2][0], m3[2][1], [[0, s(0.12)], [s(0.09), s(0.09)], [s(0.14), 0]]), "outer", false);
    b.via(...m3[2], 2.0);
    b.pin(...ms2.at(-1));

    // 3. Lower-right sweeping return cradle beside Platform notes / footer.
    const lY = rowTop(2) + 28;
    const drop = Math.max(54, Math.min(130, frameHeight - lY - 46));
    const l1 = b.wire(traceSteps(rootX, lY,      [[s(0.16), 0], [s(0.07), s(0.07)], [0, drop - s(0.07)], [s(0.08), -s(0.08)], [s(0.22), 0], [s(0.08), -s(0.08)]]), "inner", true, true);
    const l2 = b.wire(traceSteps(rootX, lY + 10, [[s(0.12), 0], [s(0.06), s(0.06)], [0, drop - s(0.06) + 10], [s(0.24), 0], [s(0.09), -s(0.09)]]), "mid", false);
    b.root(rootX, lY);
    b.root(rootX, lY + 10);
    b.via(...l1.at(-1));
    b.pin(...l2.at(-1));

    mountSide(svg, wires, nodes, pulses, false);
  }

  function mountSide(svg, wires, nodes, pulses, isLeft) {
    const layer = document.createElementNS(ns, "g");
    layer.innerHTML = \`<g class="connectors">\${wires.join("")}</g><g class="connector-nodes">\${nodes.join("")}</g>\`;
    svg.append(layer);

    if (!motion.matches) return;
    const sideOffset = isLeft ? 0 : 0.37;
    pulses.forEach((spec, idx) => {
      const phase = (sideOffset + idx * 0.16) % (1 - travelShare);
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
  --wash: light-dark(oklch(55% 0.14 var(--hue) / 0.018), oklch(66% 0.14 var(--hue) / 0.025));
  --wire-inner: light-dark(oklch(46% 0.13 var(--hue) / 0.50), oklch(76% 0.10 var(--hue) / 0.58));
  --wire-mid: light-dark(oklch(48% 0.12 var(--hue) / 0.36), oklch(70% 0.10 var(--hue) / 0.42));
  --wire-outer: light-dark(oklch(48% 0.10 var(--hue) / 0.22), oklch(64% 0.09 var(--hue) / 0.26));
  --node-accent: light-dark(oklch(44% 0.14 var(--hue)), oklch(84% 0.10 var(--hue)));
  --node-glow: light-dark(oklch(48% 0.14 var(--hue) / 0.30), oklch(80% 0.14 var(--hue) / 0.48));
  --pulse-main: light-dark(oklch(52% 0.20 calc(var(--hue) + 20)), oklch(86% 0.14 calc(var(--hue) + 20)));
  --pulse-alt: light-dark(oklch(56% 0.16 var(--hue)), oklch(92% 0.08 var(--hue)));
}
.gutter-art {
  position: absolute; top: 0; bottom: 0; height: 100%;
  width: calc(50% - min(45.5%, 37rem)); overflow: visible;
}
.gutter-left {
  left: 0;
  background: radial-gradient(ellipse 48% 28% at 64% 68%, var(--wash) 0%, transparent 100%);
  mask-image: linear-gradient(to left, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 55%, rgb(0 0 0 / 0.65) 74%, rgb(0 0 0 / 0.25) 88%, transparent 100%);
}
.gutter-right {
  right: 0;
  background: radial-gradient(ellipse 48% 30% at 36% 48%, var(--wash) 0%, transparent 100%);
  mask-image: linear-gradient(to right, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 55%, rgb(0 0 0 / 0.65) 74%, rgb(0 0 0 / 0.25) 88%, transparent 100%);
}
.connector-nodes { filter: drop-shadow(0 0 1.8px var(--node-glow)); }
@media (max-width: 96rem) {
  .gutter-left {
    mask-image: linear-gradient(to left, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 66%, rgb(0 0 0 / 0.45) 86%, transparent 100%);
  }
  .gutter-right {
    mask-image: linear-gradient(to right, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 66%, rgb(0 0 0 / 0.45) 86%, transparent 100%);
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
