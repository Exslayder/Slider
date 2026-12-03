import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { slotTitle, type Config, type Slot } from "./types";

const TAU = Math.PI * 2;
const NS = "http://www.w3.org/2000/svg";

// Frame-step cap for scale/opacity animation (OPie XTScaleSpeed=0, OneRingIndication.lua:89-92).
const SCALE_STEP_CAP = 1 / 60;

function animDurMs(): number {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return 1;
  const v = Number(cfg?.appearance.zoomMs ?? 220);
  return Math.max(100, Math.min(600, Number.isFinite(v) ? v : 220));
}

function pointerMul(): number {
  const v = Number(cfg?.appearance.pointerSpeed ?? 1);
  return Math.max(0.4, Math.min(3, Number.isFinite(v) ? v : 1));
}

const stage = document.getElementById("stage") as HTMLElement;
const svg = document.getElementById("ring") as unknown as SVGSVGElement;
const wheel = document.getElementById("wheel") as unknown as SVGGElement;
const hub = document.getElementById("hub") as HTMLElement;
const hubIcon = document.getElementById("hub-icon") as HTMLElement;
const slotLabel = document.getElementById("slot-label") as HTMLElement;

let cfg: Config | null = null;
let iconCache: Record<string, string> = {};

let monW = 1;
let monH = 1;
let centerPhys = { x: 0, y: 0 };
let cursorPhys = { x: 0, y: 0 };

let geom = { r0: 52, r1: 118, icon: 40 };
let rootItems: Slot[] = [];
let items: Slot[] = [];
let active = -1;
let meta: { mid: number; el: SVGGElement }[] = [];
// Per-slot CSS scale of the inner .node node (OPie OneRingIndication hover).
let curScale: number[] = [];
let selCircle: SVGCircleElement | null = null;
let selPointer: SVGGElement | null = null;

let isOpen = false;
let isClosing = false;
let curRaf = 0;
let revealRaf = 0;
let pointerRaf = 0;
let pointerAngle = 0;
let pointerLast = 0;
// Global zoom of the wheel; the center ring and pointer scale with it.
let ringMul = 1;

// Single RAF engine for the ring zoom (OPie XTZoomScale style).
let anim: { phase: "idle" | "open" | "close"; eleft: number; dur: number } = {
  phase: "idle",
  eleft: 0,
  dur: 1,
};
let animRaf = 0;
let animLast = 0;
let animFinish: (() => void) | null = null;

function applyRingFrame(d: number) {
  if (anim.phase === "open") {
    // OPie zoom-in: the ring starts at 1/cos(65°) ≈ 2.37 and settles on 1.
    stage.style.transform = `scale(${1 / Math.max(0.2, Math.cos(65 * (Math.PI / 180) * d))})`;
    stage.style.opacity = `${1 - d}`;
  } else if (anim.phase === "close") {
    // OPie ORI_ZoomOut: 0.75 → 1.75 zoom, alpha follows d, every sector flies
    // out (1-d)*150 px along its normal twisted by the closing 45°.
    stage.style.transform = `scale(${1.75 - 0.75 * d})`;
    stage.style.opacity = `${d}`;
    const prog = (1 - d) * 150;
    for (const m of meta) {
      const el = m.el.querySelector<SVGGElement>(".node > .node");
      if (!el) continue;
      const baseAngle = 45 + 45 * d + (m.mid * 180) / Math.PI;
      const rad = ((baseAngle - 90) * Math.PI) / 180;
      const tx = (Math.cos(rad) * prog).toFixed(2);
      const ty = (Math.sin(rad) * prog).toFixed(2);
      // Translate lives in its own CSS property: the sector scale set by
      // updateScales() must stay untouched during the zoom-out.
      el.style.translate = `${tx}px ${ty}px`;
    }
  }
  if (d === 0) anim.phase = "idle";
}

function animLoop(ts: number) {
  animRaf = 0;
  if (!animLast) animLast = ts;
  const dt = Math.min(50, Math.max(0, ts - animLast));
  animLast = ts;
  anim.eleft = Math.max(0, anim.eleft - dt);
  const d = Math.max(0, anim.eleft / anim.dur);
  applyRingFrame(d);
  // Keep the per-sector scale glued to the active sector for the whole zoom,
  // not only after pointerLoop starts (otherwise the tile jumps 1.10 -> 1.0).
  if (anim.phase !== "idle") updateScales();
  if (anim.phase === "idle") {
    animLast = 0;
    const done = animFinish;
    animFinish = null;
    if (done) done();
    if (isOpen && !isClosing && !pointerRaf) {
      pointerRaf = requestAnimationFrame(pointerLoop);
    }
    return;
  }
  animRaf = requestAnimationFrame(animLoop);
}

function svgEl<K extends keyof SVGElementTagNameMap>(
  tag: K,
  attrs: Record<string, string | number> = {},
): SVGElementTagNameMap[K] {
  const el = document.createElementNS(NS, tag) as SVGElementTagNameMap[K];
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
  return el;
}

function sectorPath(r0: number, r1: number, a0: number, a1: number): string {
  const pt = (r: number, a: number) => [Math.cos(a) * r, Math.sin(a) * r];
  const large = a1 - a0 > Math.PI ? 1 : 0;
  const [x0, y0] = pt(r1, a0);
  const [x1, y1] = pt(r1, a1);
  const [x2, y2] = pt(r0, a1);
  const [x3, y3] = pt(r0, a0);
  return [
    `M ${x0.toFixed(2)} ${y0.toFixed(2)}`,
    `A ${r1} ${r1} 0 ${large} 1 ${x1.toFixed(2)} ${y1.toFixed(2)}`,
    `L ${x2.toFixed(2)} ${y2.toFixed(2)}`,
    `A ${r0} ${r0} 0 ${large} 0 ${x3.toFixed(2)} ${y3.toFixed(2)}`,
    "Z",
  ].join(" ");
}

function iconPath(slot: Slot): string {
  const custom = (slot.icon || "").trim();
  if (custom) return custom;
  return slot.kind === "url" ? "" : (slot.target || "").trim();
}

function iconKey(slot: Slot): string {
  return iconPath(slot).toLowerCase();
}

function iconFor(slot: Slot): string | undefined {
  const k = iconKey(slot);
  return k ? iconCache[k] : undefined;
}

function activeSlots(list: Slot[]): Slot[] {
  return (list || []).filter((s) => s.target && s.target.trim().length > 0);
}

function preloadIcons(slots: Slot[]) {
  const targets = new Set<string>();
  for (const s of slots) {
    const p = iconPath(s);
    if (p) targets.add(p);
  }
  for (const t of targets) {
    const k = t.toLowerCase();
    if (k in iconCache) continue;
    invoke<string | null>("icon_data_url", { path: t })
      .then((url) => {
        if (url) {
          iconCache[k] = url;
          if (isOpen) {
            renderWheel();
            if (active >= 0) updateHub(items[active] || null);
          }
        }
      })
      .catch(() => {});
  }
}

function buildWheel(list: Slot[]) {
  wheel.innerHTML = "";
  meta = [];
  selCircle = null;
  selPointer = null;
  if (!list.length) return;

  const n = Math.max(1, list.length);
  curScale = new Array(n).fill(1);
  const step = TAU / n;
  const { r0, r1, icon } = geom;
  const acc = cfg?.appearance.accent || "#3ce0c8";

  const pad = 6;
  const img = icon - pad;

  for (let i = 0; i < n; i++) {
    const a0 = -Math.PI / 2 - step / 2 + i * step;
    const a1 = a0 + step;
    const mid = (a0 + a1) / 2;

    const g = svgEl("g", { class: "slot" }) as SVGGElement;
    const hit = svgEl("path", { d: sectorPath(r0, r1, a0, a1), class: "hit" });
    g.appendChild(hit);

    const rm = (r0 + r1) / 2;
    const grp = svgEl("g", {
      class: "node",
      transform: `translate(${(Math.cos(mid) * rm).toFixed(2)} ${(Math.sin(mid) * rm).toFixed(2)})`,
    });

    // The node carries the CSS hover transform; the parent keeps the SVG
    // position attribute, otherwise CSS transforms would replace it and the
    // tile would jump to the ring center.
    const node = svgEl("g", { class: "node" });

    // WoW-styled icon tile: dark plate + accent border.
    node.appendChild(
      svgEl("rect", {
        x: -icon / 2,
        y: -icon / 2,
        width: icon,
        height: icon,
        rx: 5,
        class: "tile",
      }),
    );

    const inner = svgEl("g", { class: "ico" });

    const slot = list[i];
    const url = slot ? iconFor(slot) : undefined;
    if (url) {
      inner.appendChild(
        svgEl("image", {
          href: url,
          x: -img / 2,
          y: -img / 2,
          width: img,
          height: img,
          preserveAspectRatio: "xMidYMid meet",
        }),
      );
    } else {
      const title = slot ? slotTitle(slot) : "?";
      const text = svgEl("text", {
        class: "glyph",
        "text-anchor": "middle",
        "dominant-baseline": "central",
        y: 1,
        "font-size": Math.round(icon * 0.45),
      });
      text.textContent = (title || "?").trim().slice(0, 1).toUpperCase();
      inner.appendChild(text);
    }
    node.appendChild(inner);
    grp.appendChild(node);
    g.appendChild(grp);
    wheel.appendChild(g);
    meta.push({ mid, el: g });
  }

  // OPie pointer: an arrow that smoothly turns toward the cursor.
  // g.sel-pointer carries the rAF rotate; the inner group is what CSS animates.
  const rm = (r0 + r1) / 2;
  const S = (2 * Math.PI) / 9;
  // Thickness cap; the joint bulges inwards by (t / 2) * sin(S), which is why
  // the ring clearance below is reserved against that bulge.
  const tMax = 4.5;
  // Apex never sits further out than this, whatever the ring radius is.
  const tipMax = 52;
  // Air around the chevron: px between the ring stroke and any part of the
  // body, and between the tip and the item disks. The pointer pops in at
  // scale .7 and grows to 1, so these gaps have to hold at rest too.
  const ringClear = 3;
  const tipClear = 3;
  // Nominal chevron height, joint bulge included.
  const bodyH = 12.65;
  // The ring never collapses into a dot, however small the wheel is.
  const ringFloor = 9.9;
  // Furthest the chevron tip may reach without touching the item disks.
  const gap = rm - (icon / 2) * 1.1 * Math.SQRT2 - 2;
  // Ring radius is independent of the chevron size: 33 is the historical cap,
  // so growing the pointer never pushes the ring outward.
  let R = Math.max(18, Math.min(33, r0 - 20, gap - 9));
  R = Math.max(ringFloor, Math.min(R, gap - 9.5));
  const bulgeOf = (thick: number) => (thick / 2) * Math.sin(S);
  // Free band above the ring stroke, against what the nominal chevron wants:
  // gap to the ring + body + gap to the disks. A wheel too small to host that
  // shrinks all three proportionally instead of crushing the ring.
  const room = Math.max(0, gap - R - 1.25);
  const fit = Math.max(0.35, Math.min(1, room / (ringClear + bodyH + tipClear)));
  const height = bodyH * fit;
  const rc = ringClear * fit;
  // A joint thicker than the body would turn the notch inside out, so the
  // thickness follows the height when the wheel is cramped.
  const t = Math.max(
    2.5,
    Math.min(Math.max(2.75, Math.min(tMax, R * 0.14)), 2 * Math.sin(S) * (height - 0.6)),
  );
  const bulge = bulgeOf(t);
  const A = Math.min(tipMax - 0.5, R + 1.25 + rc + height, gap - tipClear * fit);
  const D = Math.max(0.5, A - R - 1.25 - rc - bulge);
  const w = D * Math.tan(S);
  const outerHalf = w + (t / 2) * Math.cos(S);
  const innerHalf = w - (t / 2) * Math.cos(S);
  const oy = A - D + bulge;
  const iy = A - D - bulge;
  const nTip = A - t / (2 * Math.sin(S));
  // The chevron is drawn wide on purpose: the horizontal stretch keeps the
  // depth and the clearance to the ring, it only flattens the bend. It is
  // capped by the free radius left at the outer corners, so the tips never
  // reach the item disks.
  const widenMax = Math.sqrt(Math.max(0, A * A - oy * oy)) / Math.max(outerHalf, 1e-6);
  const widen = Math.max(0.2, Math.min(2, widenMax));
  const ox = outerHalf * widen;
  const ix = innerHalf * widen;
  const d = [
    `M 0 ${(-A).toFixed(1)}`,
    `L ${ox.toFixed(1)} ${(-oy).toFixed(1)}`,
    `L ${ix.toFixed(1)} ${(-iy).toFixed(1)}`,
    `L 0 ${(-nTip).toFixed(1)}`,
    `L ${(-ix).toFixed(1)} ${(-iy).toFixed(1)}`,
    `L ${(-ox).toFixed(1)} ${(-oy).toFixed(1)}`,
    "Z",
  ].join(" ");
  const pointer = svgEl("g", { class: "sel-pointer" }) as SVGGElement;
  const pointerIn = svgEl("g", { class: "sel-pointer-in" });
  pointerIn.appendChild(svgEl("path", { d, fill: acc, stroke: "none" }));
  pointer.appendChild(pointerIn);
  selPointer = pointer;

  const circle = svgEl("circle", {
    cx: 0,
    cy: 0,
    r: R,
    fill: "none",
    class: "sel-circle",
  }) as SVGCircleElement;
  selCircle = circle;

  // The center ring and its pointer grow with the global ring scale.
  const center = svgEl("g", { transform: `scale(${ringMul.toFixed(3)})` });
  center.appendChild(pointer);
  center.appendChild(circle);
  wheel.appendChild(center);
}

function applyAppearance() {
  if (!cfg) return;
  const a = cfg.appearance;
  // Global zoom of the whole wheel: radius, dead zone, tiles and pointer.
  const ringScale = Math.max(0.5, Math.min(2, Number(a.ringScale) || 1));
  ringMul = ringScale;
  geom.r1 = Math.max(90, Math.min(260, a.radius)) * ringScale;
  geom.r0 = Math.max(40, Math.min(geom.r1 - 30, a.deadZone * ringScale));
  geom.icon = Math.max(26, Math.min(100, a.iconSize)) * ringScale;
  document.documentElement.style.setProperty("--accent", a.accent);
  document.documentElement.style.setProperty("--hub-scale", String(ringScale));
}

let enterTimer = 0;

function clearEnter() {
  if (enterTimer) {
    clearTimeout(enterTimer);
    enterTimer = 0;
  }
  wheel.classList.remove("enter");
  wheel.removeEventListener("animationend", clearEnter);
}

function renderWheel() {
  clearEnter();
  items = activeSlots(rootItems);
  buildWheel(items);
  setSelection(-1, true);
}

function setSelection(idx: number, force = false) {
  const prev = active;
  if (idx === prev && !force) return;
  active = idx;
  meta.forEach((m, i) => m.el.classList.toggle("on", i === idx));
  const has = idx >= 0;
  wheel.classList.toggle("has-sel", has);
  if (selCircle) selCircle.classList.toggle("on", has);
  if (selPointer) selPointer.classList.toggle("on", has);
  hub.classList.toggle("show", has);
  updateHub(has ? items[idx] : null);
  placeLabel(idx);
  // Play the entrance only on the first pick of an open; re-hover stays quiet.
  if (prev < 0 && idx >= 0) {
    wheel.classList.remove("enter");
    void wheel.getBoundingClientRect();
    wheel.classList.add("enter");
    wheel.removeEventListener("animationend", clearEnter);
    wheel.addEventListener("animationend", clearEnter, { once: true });
    if (enterTimer) clearTimeout(enterTimer);
    enterTimer = window.setTimeout(clearEnter, 300);
  }
}

function setHubIcon(slot: Slot | null) {
  hubIcon.style.backgroundImage = "";
  hubIcon.textContent = "";
  if (!slot) return;
  const url = iconFor(slot);
  if (url) hubIcon.style.backgroundImage = `url("${url}")`;
  else
    hubIcon.textContent = (slotTitle(slot) || "?")
      .trim()
      .slice(0, 1)
      .toUpperCase();
}

function updateHub(slot: Slot | null) {
  const showIcon = cfg?.appearance.showCenterIcon !== false;
  hubIcon.classList.toggle("off", !showIcon);
  if (!slot) {
    hubIcon.style.backgroundImage = "";
    hubIcon.textContent = "";
    return;
  }
  setHubIcon(slot);
}

// The title belongs to the hovered tile: above the icons of the upper half
// (the horizontal middle counts as upper), below the icons of the lower half.
function placeLabel(idx: number) {
  const show = idx >= 0 && cfg?.appearance.showCenterCaption !== false;
  slotLabel.classList.toggle("on", show);
  if (!show) return;

  const slot = items[idx];
  if (!slot) return;

  const step = TAU / Math.max(1, items.length);
  const mid = -Math.PI / 2 + idx * step;
  const c = toCss();
  const rm = (geom.r0 + geom.r1) / 2;
  const x = c.cx + Math.cos(mid) * rm;
  const y = c.cy + Math.sin(mid) * rm;
  const above = Math.sin(mid) <= 0;
  // The hovered tile scales to 1.10, so half of that plus a small air gap.
  const gap = geom.icon * 0.55 + 9;

  slotLabel.textContent = slotTitle(slot);
  // Keep the title inside the screen even for the left/right sectors.
  const half = (slotLabel.offsetWidth || 0) / 2 + 6;
  const left = Math.min(Math.max(x, half), window.innerWidth - half);
  let top = y + (above ? -gap : gap);
  top = Math.max(top, above ? 20 : 4);
  top = Math.min(top, window.innerHeight - 4);

  slotLabel.style.left = `${left}px`;
  slotLabel.style.top = `${top}px`;
  slotLabel.style.transform = `translate(-50%, ${above ? "-100%" : "0"})`;
}

function toCss(): { cx: number; cy: number; x: number; y: number } {
  const kx = window.innerWidth / monW;
  const ky = window.innerHeight / monH;
  return {
    cx: centerPhys.x * kx,
    cy: centerPhys.y * ky,
    x: cursorPhys.x * kx,
    y: cursorPhys.y * ky,
  };
}

function hoverIndex(): number {
  if (!items.length) return -1;
  const c = toCss();
  const dx = c.x - c.cx;
  const dy = c.y - c.cy;
  const d = Math.hypot(dx, dy);
  if (d < geom.r0) return -1;
  const step = TAU / items.length;
  let a = Math.atan2(dy, dx) + Math.PI / 2 + step / 2;
  a = ((a % TAU) + TAU) % TAU;
  return Math.floor(a / step) % items.length;
}

function updateHover() {
  if (!isOpen || isClosing) return;
  const idx = hoverIndex();
  if (idx !== active) setSelection(idx);
}

function updateScales() {
  const count = items.length;
  if (!count) return;
  if (curScale.length !== count) curScale = new Array(count).fill(1);
  for (let i = 0; i < count; i++) {
    let target = 0.95;
    if (active >= 0 && i === active) target = 1.10;
    const cur = curScale[i];
    const delta = target - cur;
    const s =
      Math.abs(delta) <= SCALE_STEP_CAP
        ? target
        : cur + Math.sign(delta) * SCALE_STEP_CAP;
    curScale[i] = s;
    // Only the inner node may carry the CSS scale: the outer g.node keeps the
    // SVG translate attribute, otherwise the tile jumps to the ring centre.
    const el = meta[i]?.el.querySelector<SVGGElement>(".node > .node");
    if (el) el.style.transform = `scale(${s.toFixed(3)})`;
  }
}

function pointerLoop(ts: number) {
  if (!isOpen) {
    pointerRaf = 0;
    return;
  }
  if (!pointerLast) pointerLast = ts;
  const dt = Math.min(0.05, (ts - pointerLast) / 1000);
  pointerLast = ts;

  const c = toCss();
  const target = (Math.atan2(c.x - c.cx, -(c.y - c.cy)) * 180) / Math.PI;
  const norm = (v: number) => ((v % 360) + 360) % 360;
  const diff = norm(target - pointerAngle + 540) - 180;
  const adiff = Math.abs(diff);
  let rate: number;
  if (adiff > 60) {
    rate = 420 + 120 * Math.sin(Math.min(90, adiff - 60) * Math.PI / 180);
  } else if (adiff > 15) {
    rate = 180 + 240 * Math.sin(Math.min(90, (adiff - 15) * 2) * Math.PI / 180);
  } else {
    rate = 20 + 160 * Math.sin(Math.min(90, adiff * 6) * Math.PI / 180);
  }
  const step = rate * dt * pointerMul();
  if (adiff <= step) pointerAngle = norm(target);
  else pointerAngle = norm(pointerAngle + Math.sign(diff) * step);
  if (selPointer) selPointer.setAttribute("transform", `rotate(${pointerAngle})`);
  if (!isClosing) updateScales();

  pointerRaf = requestAnimationFrame(pointerLoop);
}

function closeMenu(run: boolean) {
  if (!isOpen || isClosing) return;
  isClosing = true;
  if (run) {
    const slot = active >= 0 ? items[active] : null;
    if (slot) invoke("execute_action", { action: slot }).catch(() => {});
  }

  function finish() {
    clearEnter();
    isOpen = false;
    isClosing = false;
    animFinish = null;
    // No frame loop may survive the close: kill reveal, hover and pointer loops.
    if (pointerRaf) {
      cancelAnimationFrame(pointerRaf);
      pointerRaf = 0;
    }
    if (curRaf) {
      cancelAnimationFrame(curRaf);
      curRaf = 0;
    }
    if (revealRaf) {
      cancelAnimationFrame(revealRaf);
      revealRaf = 0;
    }
    pointerLast = 0;
    // Drop the spread transform so the next open starts from the ring position.
    for (const m of meta) {
      const el = m.el.querySelector<SVGGElement>(".node > .node");
      if (el) {
        el.style.transform = "";
        el.style.translate = "";
      }
    }
    wheel.innerHTML = "";
    meta = [];
    active = -1;
    slotLabel.classList.remove("on");
    invoke("menu_closed").catch(() => {});
  };

  // Both exit paths (explicit pick and dismiss) share one zoom-out; finish()
  // fires from animLoop once the close phase settles on "idle".
  anim.phase = "close";
  anim.dur = animDurMs();
  anim.eleft = anim.dur;
  animFinish = finish;
  animLast = 0;
  applyRingFrame(1);
  if (animRaf) cancelAnimationFrame(animRaf);
  animRaf = requestAnimationFrame(animLoop);
}

function openMenu(payload: {
  cx: number;
  cy: number;
  monW: number;
  monH: number;
  scale?: number;
  config: Config;
}) {
  cfg = payload.config;
  rootItems = activeSlots(cfg.ring.slots || []);
  monW = payload.monW || 1;
  monH = payload.monH || 1;
  centerPhys = { x: payload.cx, y: payload.cy };
  cursorPhys = { x: payload.cx, y: payload.cy };
  // Drop the previous wheel state so every open starts from a collapsed ring.
  if (revealRaf) {
    cancelAnimationFrame(revealRaf);
    revealRaf = 0;
  }
  isClosing = false;
  // A previous zoom-out may still be in flight: kill its frame and its pending
  // finish(), otherwise that stale callback fires on the new zoom-in and
  // self-destructs the freshly opened menu.
  if (animRaf) {
    cancelAnimationFrame(animRaf);
    animRaf = 0;
  }
  animFinish = null;
  anim.phase = "idle";
  animLast = 0;
  clearEnter();
  isOpen = true;
  active = -1;
  meta = [];
  wheel.innerHTML = "";
  pointerAngle = 0;
  pointerLast = 0;

  const scale = payload.scale && payload.scale > 0.5 ? payload.scale : 1;
  const wantW = monW / scale;
  let tries = 0;

  const layout = () => {
    if (!isOpen || isClosing) return;
    const w = window.innerWidth;
    const h = window.innerHeight;
    // The window is resized to the monitor right before the event; wait until
    // the webview reports the final CSS size (otherwise the ring lands in the
    // top-left corner of a stale 320x320 viewport).
    if (Math.abs(w - wantW) > 3 && tries < 20) {
      tries += 1;
      requestAnimationFrame(layout);
      return;
    }

    applyAppearance();

    const kx = w / monW;
    const ky = h / monH;
    svg.setAttribute("viewBox", `0 0 ${w} ${h}`);
    wheel.setAttribute("transform", `translate(${centerPhys.x * kx} ${centerPhys.y * ky})`);
    stage.style.transformOrigin = `${centerPhys.x * kx}px ${centerPhys.y * ky}px`;
    hub.style.left = `${centerPhys.x * kx}px`;
    hub.style.top = `${centerPhys.y * ky}px`;

    renderWheel();
    preloadIcons(rootItems);

    void stage.offsetWidth;
    // Start the zoom-in in the next frame so the freshly rendered small ring is
    // committed first; otherwise the first open skips the animation.
    anim.dur = animDurMs();
    anim.eleft = anim.dur;
    anim.phase = "open";
    animLast = 0;
    applyRingFrame(1);
    if (animRaf) cancelAnimationFrame(animRaf);
    animRaf = requestAnimationFrame(animLoop);
  };

  requestAnimationFrame(layout);
}

listen("menu", (e) => openMenu(e.payload as never));
listen("cursor", (e) => {
  if (!isOpen) return;
  cursorPhys = e.payload as { x: number; y: number };
  if (!curRaf) {
    curRaf = requestAnimationFrame(() => {
      curRaf = 0;
      updateHover();
    });
  }
});
listen("release", () => closeMenu(true));
listen("dismiss", () => closeMenu(false));

window.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && isOpen) closeMenu(false);
});

invoke<Config>("get_config")
  .then((c) => {
    cfg = c;
    rootItems = activeSlots(c.ring.slots || []);
    applyAppearance();
    preloadIcons(rootItems);
  })
  .catch(() => {});

listen<Config>("config-changed", (e) => {
  cfg = e.payload;
  rootItems = activeSlots(cfg.ring.slots || []);
  applyAppearance();
  preloadIcons(rootItems);
  if (isOpen && !isClosing) {
    // Live config change: rebuild the ring in place. The wheel is hidden while
    // it is rebuilt, so fresh nodes land straight in their open state and the
    // reveal cascade is not replayed.
    wheel.style.display = "none";
    renderWheel();
    void svg.getBoundingClientRect();
    wheel.style.display = "";
    pointerLast = 0;
    updateHover();
  }
});

// All listeners are registered: the backend may deliver a queued menu payload.
// A tiny delay lets the event registrations reach the backend first.
window.setTimeout(() => {
  invoke("overlay_ready").catch(() => {});
}, 50);

window.addEventListener("error", (e) => {
  invoke("log_js", { msg: `${e.message} @${e.filename}:${e.lineno}:${e.colno}` }).catch(() => {});
});
window.addEventListener("unhandledrejection", (e) => {
  invoke("log_js", { msg: "rejection: " + String((e as PromiseRejectionEvent).reason) }).catch(() => {});
});
