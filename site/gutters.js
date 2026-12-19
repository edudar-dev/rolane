// Desktop side gutters: traced directly from rolane's reference mockup.
// Coordinates are authored in mockup units relative to <main>'s edge and scaled to the
// live row dividers (Row 0/1, Row 1/2, Row 2/Footer) via ResizeObserver. Left side
// continues the banner's vertical drop into a wide lower-left PCB field; right side
// fans from the Row 0/1 divider up-right and mid-right, returning cleanly into the footer.

// Keep browser code as a source literal because Wrangler rewrites JS functions when bundling.
const gutterSource = `function renderGutters() {
  const ns = "http://www.w3.org/2000/svg";
  const motion = matchMedia("(prefers-reduced-motion: no-preference)");
  const frame = document.querySelector(".frame");
  const leftSvg = document.querySelector(".gutter-left");
  const rightSvg = document.querySelector(".gutter-right");
  if (!frame || !leftSvg || !rightSvg) return;

  const minGutterWidth = 36;
  const contentGap = 10;
  const tipRadius = 2.1;
  const viaStroke = 1.15;
  // Round outward so even the painted via edge clears main.
  const tipInset = Math.ceil(contentGap + tipRadius + viaStroke / 2);
  const cycle = { duration: 14000, iterations: Infinity, easing: "linear" };
  const travelShare = 0.28;
  const maxPulseOpacity = 0.58;

  // Build exact 0/45/90-degree polylines from relative steps while preserving exact start coords.
  function traceSteps(x0, y0, moves) {
    let x = x0, y = y0;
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
        nodes.push(\`<circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="\${r}" fill="var(--knockout)" stroke="var(--node-accent)" stroke-width="\${viaStroke}"/>\`);
      },
      pin(x, y, r = 1.6) {
        nodes.push(\`<circle cx="\${x.toFixed(1)}" cy="\${y.toFixed(1)}" r="\${r}" fill="var(--node-accent)"/>\`);
      }
    };
  }

  function drawLeft(svg, rowRects, frameTop, frameHeight, inletRect) {
    svg.replaceChildren();
    const rect = svg.getBoundingClientRect();
    const width = rect.width;
    if (width < minGutterWidth || !rowRects.length) return;
    svg.setAttribute("viewBox", \`0 0 \${width} \${frameHeight}\`);

    const rowAt = idx => rowRects[Math.min(idx, rowRects.length - 1)];
    const row0Top = Math.round(rowAt(0).top - frameTop);
    const div1Y = Math.round(rowAt(1).top - frameTop);
    const div2Y = Math.round(rowAt(2).top - frameTop);
    const footY = Math.round(rowAt(2).bottom - frameTop);
    // Scale mockup pixel units (gutter ~1000u, row height ~300u) to live layout cleanly.
    const k = Math.max(0.58, Math.min(1.0, Math.max(width, 560) / 960));
    const u = v => Math.round(v * k);
    const lx = dist => Math.round(width - dist * k);

    const wires = [], nodes = [], pulses = [];
    const b = makeBuilder(wires, nodes, pulses);

    // 1. Banner-to-gutter vertical conduit: align to exact sub-pixel x=24 exit of .spread .inlet.
    const hasInlet = inletRect && inletRect.height > 10;
    const dropTop = hasInlet ? Math.max(0, inletRect.bottom - frameTop - 1) : Math.max(0, row0Top - 44);
    const scale = hasInlet
      ? (inletRect.width ? Math.min(inletRect.width / 460, inletRect.height / 245) : inletRect.height / 245)
      : 1;
    const dropX = hasInlet ? (inletRect.left - rect.left + 24 * scale) : lx(330);
    const elbowY = Math.max(dropTop + u(140), div1Y - u(16));
    const jog1 = width < 150 ? -Math.min(24, Math.max(8, dropX - 6)) : Math.min(u(80), Math.max(0, width - dropX - 72));
    const jog2 = width < 150 ? 0 : Math.min(u(40), Math.max(0, width - (dropX + jog1) - 36));
    const conduit = b.wire(traceSteps(dropX, dropTop, [
      [0, elbowY - dropTop], [jog1, Math.abs(jog1)], [0, u(86)], [jog2, Math.abs(jog2)]
    ]), "inner", true, false);
    b.via(...conduit.at(-1));

    // Upper-mid vertical PCB islands beside Install (matching mockup x=-170..-236).
    const v1 = b.wire(traceSteps(lx(236), div1Y - u(24), [[0, u(180)], [u(24), u(24)]]), "mid", false);
    b.via(...v1[0]); b.via(...v1.at(-1));
    const v2 = b.wire(traceSteps(lx(174), div1Y + u(30), [[-u(34), u(34)], [0, u(104)], [u(20), u(20)]]), "inner", false);
    b.via(...v2[0]); b.via(...v2.at(-1));

    // 2. Primary Row 1/2 divider bus (mockup y=963) — 4 lanes with circular content-side tips.
    const tipX = width - tipInset;
    const m0 = b.wire(traceSteps(tipX, div2Y - 12, [
      [-u(100), 0], [-u(48), -u(48)], [-u(110), 0], [-u(28), -u(28)], [0, -u(70)], [-u(18), -u(18)], [-u(86), 0], [-u(22), -u(22)], [-u(76), 0]
    ]), "inner", true, true);
    b.via(...m0[0], tipRadius); b.via(...m0.at(-1));

    const m1 = b.wire(traceSteps(tipX, div2Y - 4, [
      [-u(104), 0], [-u(44), -u(44)], [-u(240), 0], [-u(46), -u(46)], [-u(184), 0], [-u(28), -u(28)]
    ]), "inner", true, false);
    b.via(...m1[0], tipRadius); b.via(...m1.at(-1));

    const m2 = b.wire(traceSteps(tipX, div2Y + 4, [
      [-u(108), 0], [-u(48), u(48)], [-u(106), 0]
    ]), "inner", false);
    b.via(...m2[0], tipRadius); b.via(...m2.at(-1));

    const m3 = b.wire(traceSteps(tipX, div2Y + 12, [
      [-u(104), 0], [-u(50), u(50)], [-u(58), 0], [-u(46), u(46)], [0, u(54)]
    ]), "mid", true, false);
    b.via(...m3[0], tipRadius); b.via(...m3.at(-1));

    // Secondary branch dropping straight down near Supported targets / footer (mockup x=-154).
    const dDrop = b.wire(traceSteps(lx(154), div2Y + u(78), [[0, Math.min(u(148), Math.max(u(80), footY - div2Y - u(70)))]]), "mid", false);
    b.via(...dDrop[0]); b.via(...dDrop.at(-1));
    b.via(lx(154), div2Y + u(122), 2.3);

    // 3. Mid-left floating PCB buses & islands (matching mockup x=-300..-890, y=740..1240).
    const f1 = b.wire(traceSteps(lx(608), div1Y + u(74), [[u(32), 0], [u(68), u(68)], [u(84), 0], [u(20), u(20)]]), "mid", false);
    b.via(...f1[0]); b.via(...f1.at(-1));

    const f2 = b.wire(traceSteps(lx(824), div1Y + u(78), [[u(58), u(58)]]), "outer", false);
    b.via(...f2[0]); b.via(...f2.at(-1));

    const f3 = b.wire(traceSteps(lx(878), div1Y + u(140), [[u(74), 0], [u(32), u(32)], [u(78), 0], [u(26), u(26)]]), "outer", false);
    b.via(...f3[0]); b.via(...f3.at(-1));

    const f4 = b.wire(traceSteps(lx(830), div1Y + u(220), [[u(24), -u(24)], [u(122), 0]]), "outer", false);
    b.via(...f4[0]); b.via(...f4.at(-1));

    const f5 = b.wire(traceSteps(lx(636), div2Y - u(26), [[u(32), -u(32)], [u(104), 0], [u(12), u(12)], [u(48), 0]]), "mid", true, false);
    b.via(...f5[0]); b.via(...f5.at(-1));

    const f6 = b.wire(traceSteps(lx(342), div2Y - u(28), [[0, u(22)], [-u(40), u(40)], [-u(94), 0], [-u(42), u(42)], [-u(110), 0], [-u(22), -u(22)], [-u(156), 0], [-u(42), -u(42)], [-u(54), 0]]), "mid", true, true);
    b.via(...f6[0]); b.via(...f6.at(-1));

    const f7 = b.wire(traceSteps(lx(776), div2Y + u(142), [[u(144), 0], [u(74), -u(74)]]), "outer", false);
    b.via(...f7[0]); b.via(...f7.at(-1));

    // Lower-left sweeping return island beside Supported targets (kept cleanly above page bottom).
    const f8BaseY = Math.min(footY + u(24), div2Y + u(248));
    const f8 = b.wire(traceSteps(lx(676), f8BaseY, [[u(46), -u(46)], [0, -u(48)], [u(84), -u(84)], [u(102), 0], [u(16), u(16)], [0, u(82)]]), "mid", false);
    b.via(...f8[0]); b.via(...f8.at(-1));

    const f9 = b.wire(traceSteps(lx(354), div2Y + u(108), [[u(28), -u(28)], [u(102), 0], [u(22), -u(22)], [u(32), 0]]), "inner", false);
    b.via(...f9[0]); b.via(...f9.at(-1));

    // Lower-left horizontal fade stub (mockup x=-520..-840, y=1140).
    const f10 = b.wire(traceSteps(lx(840), div2Y + u(198), [[u(148), 0], [u(38), -u(38)], [u(96), 0]]), "outer", false);
    b.via(...f10[0]); b.via(...f10.at(-1));

    mountSide(svg, wires, nodes, pulses, true);
  }

  function drawRight(svg, rowRects, frameTop, frameHeight) {
    svg.replaceChildren();
    const width = svg.getBoundingClientRect().width;
    if (width < minGutterWidth || !rowRects.length) return;
    svg.setAttribute("viewBox", \`0 0 \${width} \${frameHeight}\`);

    const rowAt = idx => rowRects[Math.min(idx, rowRects.length - 1)];
    const row0Top = Math.round(rowAt(0).top - frameTop);
    const div1Y = Math.round(rowAt(1).top - frameTop);
    const footY = Math.round(rowAt(2).bottom - frameTop);
    const row0H = Math.max(240, div1Y - row0Top);
    const k = Math.max(0.58, Math.min(1.0, Math.max(width, 560) / 960));
    const u = v => Math.round(v * k);
    const rx = dist => Math.round(dist * k);

    const wires = [], nodes = [], pulses = [];
    const b = makeBuilder(wires, nodes, pulses);

    // 1. Primary Row 0/1 divider bundle (mockup y=672) — 4 lanes with circular content-side tips.
    const tipX = tipInset;
    const r0 = b.wire(traceSteps(tipX, div1Y - 12, [[u(106), 0], [u(48), -u(48)], [0, -Math.round(row0H * 0.28)]]), "inner", true, false);
    b.via(...r0[0], tipRadius); b.via(...r0.at(-1));
    const r0TopY = r0.at(-1)[1] - u(26);
    const r0Top = b.wire(traceSteps(rx(162), r0TopY, [[0, -Math.round(row0H * 0.28)]]), "mid", false);
    b.via(...r0Top[0]); b.via(...r0Top.at(-1));

    const r1 = b.wire(traceSteps(tipX, div1Y - 4, [[u(108), 0], [u(56), -u(56)], [u(94), 0]]), "inner", true, true);
    b.via(...r1[0], tipRadius); b.via(...r1.at(-1));

    const r2 = b.wire(traceSteps(tipX, div1Y + 4, [[u(108), 0], [u(46), u(46)], [u(238), 0], [u(48), u(48)]]), "inner", true, false);
    b.via(...r2[0], tipRadius); b.via(...r2.at(-1));
    b.via(rx(242), div1Y + 4 + u(46), 2.2);

    const r3 = b.wire(traceSteps(tipX, div1Y + 12, [[u(104), 0], [u(48), u(48)], [u(102), 0], [u(28), u(28)], [0, u(88)], [u(18), u(18)], [u(78), 0], [u(24), u(24)], [u(78), 0]]), "mid", true, true);
    b.via(...r3[0], tipRadius); b.via(...r3.at(-1));

    // 2. Upper-right sweeping diagonal tree (scales up beside Role presets to match mockup y=368..692).
    const u1 = b.wire(traceSteps(rx(182), div1Y - u(92), [[u(40), 0], [u(48), -u(48)], [0, -Math.round(row0H * 0.22)]]), "mid", false);
    b.via(...u1[0]); b.via(...u1.at(-1));
    const u1b = b.wire(traceSteps(rx(242), div1Y - u(116), [[u(94), 0], [u(32), -u(32)]]), "mid", false);
    b.via(...u1b.at(-1));

    const u2 = b.wire(traceSteps(rx(346), div1Y + u(20), [
      [0, -u(24)], [u(34), -u(34)], [u(96), 0], [u(34), -u(34)], [u(120), 0], [u(20), u(20)], [u(148), 0], [u(48), u(48)], [u(56), 0]
    ]), "mid", true, false);
    b.via(...u2[0]); b.via(...u2.at(-1));

    const u3StartY = Math.max(row0Top + u(46), div1Y - Math.round(row0H * 0.66));
    const u3Drop = Math.round(row0H * 0.30);
    const u3 = b.wire(traceSteps(rx(422), u3StartY, [
      [0, u3Drop], [u(14), u(14)], [u(106), 0], [u(92), -u(92)], [0, -Math.round(row0H * 0.22)], [u(58), -u(58)]
    ]), "outer", true, true);
    b.via(...u3[0]); b.via(...u3.at(-1));

    const u4 = b.wire(traceSteps(rx(564), div1Y - Math.round(row0H * 0.34), [[u(74), -u(74)], [u(148), 0]]), "outer", false);
    b.via(...u4[0]); b.via(...u4.at(-1));

    // Upper-right crown branch reaching near top of Role presets (matching mockup x=+480..+760, y=380..480).
    const u5 = b.wire(traceSteps(rx(284), row0Top + u(76), [[u(64), -u(64)], [u(84), 0]]), "outer", false);
    b.via(...u5[0]); b.via(...u5.at(-1));

    // 3. Mid-right floating horizontal & 45-degree PCB clusters (mockup x=+444..+880, y=710..910).
    const c1 = b.wire(traceSteps(rx(446), div1Y + u(54), [[u(54), 0], [u(14), u(14)], [u(98), 0], [u(28), -u(28)]]), "mid", false);
    b.via(...c1[0]); b.via(...c1.at(-1));

    const c2 = b.wire(traceSteps(rx(472), div1Y + u(108), [[u(160), 0], [u(32), u(32)]]), "mid", false);
    b.via(...c2[0]); b.via(...c2.at(-1));

    const c3 = b.wire(traceSteps(rx(662), div1Y + u(110), [[u(26), u(26)], [u(76), 0], [u(30), u(30)], [u(84), 0]]), "outer", false);
    b.via(...c3[0]); b.via(...c3.at(-1));

    const c4 = b.wire(traceSteps(rx(690), div1Y + u(106), [[u(122), 0], [u(24), -u(24)]]), "outer", false);
    b.via(...c4[0]); b.via(...c4.at(-1));

    const c5 = b.wire(traceSteps(rx(408), div1Y + u(148), [[u(20), u(20)], [u(82), 0], [u(72), u(72)], [u(32), 0]]), "mid", false);
    b.via(...c5[0]); b.via(...c5.at(-1));

    const c6 = b.wire(traceSteps(rx(768), div1Y + u(172), [[u(58), u(58)]]), "outer", false);
    b.via(...c6[0]); b.via(...c6.at(-1));

    // 4. Lower-right vertical drops & paired bottom-right return cradle into Row 2/Footer divider.
    const d1 = b.wire(traceSteps(rx(194), div1Y + u(120), [[u(18), u(18)], [0, u(104)], [-u(36), u(36)]]), "mid", false);
    b.via(...d1[0]); b.via(...d1.at(-1));
    const d2 = b.wire(traceSteps(rx(216), div1Y + u(120), [[u(26), u(26)], [0, u(186)]]), "mid", false);
    b.via(...d2[0]); b.via(...d2.at(-1));

    const retStartY = div1Y + u(152);
    const retDrop = Math.max(u(80), footY - retStartY - (u(96) + u(80) + u(42)));
    const ret = b.wire(traceSteps(rx(256), retStartY, [
      [0, u(96)], [u(80), u(80)], [0, retDrop], [-u(42), u(42)], [tipX - (rx(256) + u(80) - u(42)), 0]
    ]), "inner", true, false);
    b.via(...ret[0]); b.via(...ret.at(-1), tipRadius);

    // Paired outer return lane running cleanly parallel 10px outside/below the main cradle.
    const ret2X = rx(256) + u(80) + 10;
    const ret2StartY = retStartY + u(96) + u(80) + u(28);
    const ret2Drop = Math.max(u(48), (footY + 10) - ret2StartY - u(42));
    const ret2 = b.wire(traceSteps(ret2X, ret2StartY, [
      [0, ret2Drop], [-u(42), u(42)], [-(ret2X - u(42) - tipX), 0]
    ]), "mid", true, true);
    b.via(...ret2[0]); b.via(...ret2.at(-1), tipRadius);

    // Stepped footer accent trace below the paired cradle fanning cleanly toward the outer fade.
    const ret3 = b.wire(traceSteps(tipX, footY + 20, [
      [u(112), 0], [u(18), u(18)], [u(96), 0], [u(22), -u(22)], [u(68), 0]
    ]), "mid", false);
    b.via(...ret3[0], tipRadius); b.via(...ret3.at(-1));

    // Outer bottom-right fade branch balancing the lower-right corner.
    const retOut = b.wire(traceSteps(ret2X + u(26), footY - u(18), [
      [u(54), 0], [u(28), u(28)], [u(86), 0]
    ]), "outer", false);
    b.via(...retOut[0]); b.via(...retOut.at(-1));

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
  --wire-inner: light-dark(oklch(46% 0.13 var(--hue) / 0.56), oklch(78% 0.10 var(--hue) / 0.68));
  --wire-mid: light-dark(oklch(48% 0.12 var(--hue) / 0.42), oklch(72% 0.10 var(--hue) / 0.52));
  --wire-outer: light-dark(oklch(48% 0.10 var(--hue) / 0.26), oklch(66% 0.09 var(--hue) / 0.34));
  --node-accent: light-dark(oklch(44% 0.14 var(--hue)), oklch(85% 0.09 var(--hue)));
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
  mask-image: linear-gradient(to left, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 46%, rgb(0 0 0 / 0.55) 68%, rgb(0 0 0 / 0.16) 84%, transparent 96%);
}
.gutter-right {
  right: 0;
  background: radial-gradient(ellipse 48% 30% at 36% 48%, var(--wash) 0%, transparent 100%);
  mask-image: linear-gradient(to right, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 46%, rgb(0 0 0 / 0.55) 68%, rgb(0 0 0 / 0.16) 84%, transparent 96%);
}
/* Align the inlet fade to the same viewport x coordinates as the left gutter.
   The banner extends into main, beyond the opaque end of the gutter fade. */
.spread .inlet {
  --side-width: calc(50vw - min(45.5vw, 37rem));
  --inlet-start: max(0.5rem, var(--side-width) - 16rem);
  mask-image: linear-gradient(to right, transparent calc(var(--side-width) * .04),
    rgb(0 0 0 / .16) calc(var(--side-width) * .16),
    rgb(0 0 0 / .55) calc(var(--side-width) * .32), black calc(var(--side-width) * .54));
  mask-size: 100vw 100%; mask-position: calc(-1 * var(--inlet-start)) 0;
  mask-repeat: no-repeat;
}
.connector-nodes { filter: drop-shadow(0 0 1.8px var(--node-glow)); }
@media (max-width: 96rem) {
  .spread .inlet {
    mask-image: linear-gradient(to right, transparent 0, rgb(0 0 0 / .38) calc(var(--side-width) * .18),
      black calc(var(--side-width) * .42));
  }
  .gutter-left {
    mask-image: linear-gradient(to left, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 58%, rgb(0 0 0 / 0.38) 82%, transparent 100%);
  }
  .gutter-right {
    mask-image: linear-gradient(to right, rgb(0 0 0 / 1) 0%, rgb(0 0 0 / 1) 58%, rgb(0 0 0 / 0.38) 82%, transparent 100%);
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
