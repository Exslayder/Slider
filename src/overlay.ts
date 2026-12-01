import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { slotTitle, type Config, type Slot } from "./types";

const TAU = Math.PI * 2;
const NS = "http://www.w3.org/2000/svg";

const stage = document.getElementById("stage") as HTMLElement;const svg = document.getElementById("ring") as unknown as SVGSVGElement;
const wheel = document.getElementById("wheel") as unknown as SVGGElement;
const hub = document.getElementById("hub") as HTMLElement;
const hubIcon = document.getElementById("hub-icon") as HTMLElement;
const hubTitle = document.getElementById("hub-title") as HTMLElement;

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
let selCircle: SVGCircleElement | null = null;
let selGlow: SVGCircleElement | null = null;
let selPointer: SVGGElement | null = null;

let isOpen = false;
let isClosing = false;
let curRaf = 0;
let revealRaf = 0;
let closeTimer = 0;
let pointerRaf = 0;
let pointerAngle = 0;
let pointerLast = 0;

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

function iconKey(slot: Slot): string {
  return slot.kind === "url" ? "" : (slot.target || "").toLowerCase();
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
    if (s.kind !== "url" && s.target) targets.add(s.target);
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
  selGlow = null;
  selPointer = null;
  if (!list.length) return;

  const n = Math.max(1, list.length);
  const step = TAU / n;
  const { r0, r1, icon } = geom;
  const acc = cfg?.appearance.accent || "#3ce0c8";

  const defs = svgEl("defs");
  const grad = svgEl("radialGradient", { id: "sglow" });
  grad.append(
    svgEl("stop", { offset: "0%", "stop-color": acc, "stop-opacity": "0.38" }),
    svgEl("stop", { offset: "55%", "stop-color": acc, "stop-opacity": "0.13" }),
    svgEl("stop", { offset: "100%", "stop-color": acc, "stop-opacity": "0" }),
  );
  defs.appendChild(grad);
  wheel.appendChild(defs);

  // Soft bloom in the middle, like OPie's glow.tga
  const glow = svgEl("circle", {
    cx: 0,
    cy: 0,
    r: 64,
    fill: "url(#sglow)",
    class: "sel-glow",
  }) as SVGCircleElement;
  wheel.appendChild(glow);
  selGlow = glow;

  const pad = 6;
  const img = icon - pad;

  // Cascade budget: the whole reveal must fit into appearance.zoomMs.
  const zoomMs = Math.max(100, Math.min(600, cfg?.appearance.zoomMs ?? 220));
  const zoomStep = zoomMs / n;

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
    const delayMs = i * zoomStep;
    grp.style.setProperty("--delay", `${delayMs.toFixed(1)}ms`);
    grp.style.setProperty("--dur", `${zoomStep.toFixed(1)}ms`);
    grp.style.setProperty("--tx", `${(Math.cos(mid) * 6).toFixed(1)}px`);
    grp.style.setProperty("--ty", `${(Math.sin(mid) * 6).toFixed(1)}px`);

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
    inner.style.transitionDelay = `${(i * zoomStep).toFixed(1)}ms`;
    inner.style.transitionDuration = `${zoomStep.toFixed(1)}ms`;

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
      const title = slot ? slotTitle(slot, cfg?.language || "ru") : "?";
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
  const pointer = svgEl("g", { class: "sel-pointer" }) as SVGGElement;
  pointer.appendChild(svgEl("path", { d: "M 0 -46 L 10 -29 L -10 -29 Z", fill: acc }));
  wheel.appendChild(pointer);
  selPointer = pointer;

  const circle = svgEl("circle", {
    cx: 0,
    cy: 0,
    r: 29,
    fill: "none",
    class: "sel-circle",
  }) as SVGCircleElement;
  wheel.appendChild(circle);
  selCircle = circle;
}

function applyAppearance() {
  if (!cfg) return;
  const a = cfg.appearance;
  geom.r1 = Math.max(90, Math.min(260, a.radius));
  geom.r0 = Math.max(40, Math.min(geom.r1 - 30, a.deadZone));
  geom.icon = Math.max(26, Math.min(56, a.iconSize));
  document.documentElement.style.setProperty("--accent", a.accent);
  document.documentElement.style.setProperty(
    "--zoom",
    `${Math.max(100, Math.min(600, a.zoomMs))}ms`,
  );
}

function renderWheel() {
  items = activeSlots(rootItems);
  buildWheel(items);
  active = -1;
  setSelection(-1);
}

function setSelection(idx: number) {
  active = idx;
  meta.forEach((m, i) => m.el.classList.toggle("on", i === idx));
  const has = idx >= 0;
  wheel.classList.toggle("has-sel", has);
  if (selCircle) selCircle.classList.toggle("on", has);
  if (selGlow) selGlow.classList.toggle("on", has);
  if (selPointer) selPointer.classList.toggle("on", has);
  hub.classList.toggle("show", has);
  updateHub(has ? items[idx] : null);
}

function setHubIcon(slot: Slot | null) {
  hubIcon.style.backgroundImage = "";
  hubIcon.textContent = "";
  if (!slot) return;
  const url = iconFor(slot);
  if (url) hubIcon.style.backgroundImage = `url("${url}")`;
  else
    hubIcon.textContent = (slotTitle(slot, cfg?.language || "ru") || "?")
      .trim()
      .slice(0, 1)
      .toUpperCase();
}

function updateHub(slot: Slot | null) {
  const showIcon = cfg?.appearance.showCenterIcon !== false;
  const showCaption = cfg?.appearance.showCenterCaption !== false;
  hubIcon.classList.toggle("off", !showIcon);
  hubTitle.classList.toggle("off", !showCaption);
  if (!slot) {
    hubIcon.style.backgroundImage = "";
    hubIcon.textContent = "";
    hubTitle.textContent = "";
    return;
  }
  setHubIcon(slot);
  hubTitle.textContent = slotTitle(slot, cfg?.language || "ru");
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
  const speed = Math.max(0.4, Math.min(3, cfg?.appearance.pointerSpeed ?? 1));
  const rate =
    (180 + 240 * Math.sin((Math.min(90, Math.max((adiff - 15) * 2, 0)) * Math.PI) / 180)) *
    speed;
  const step = rate * dt;
  if (adiff <= step) pointerAngle = norm(target);
  else pointerAngle = norm(pointerAngle + Math.sign(diff) * step);
  if (selPointer) selPointer.setAttribute("transform", `rotate(${pointerAngle})`);

  pointerRaf = requestAnimationFrame(pointerLoop);
}

function closeMenu(run: boolean) {
  if (!isOpen || isClosing) return;
  isClosing = true;
  if (run) {
    const slot = active >= 0 ? items[active] : null;
    if (slot) invoke("execute_action", { action: slot }).catch(() => {});
  }
  if (closeTimer) {
    window.clearTimeout(closeTimer);
    closeTimer = 0;
  }

  const finish = () => {
    closeTimer = 0;
    isOpen = false;
    isClosing = false;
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
    stage.classList.remove("closing");
    stage.style.transition = "";
    wheel.innerHTML = "";
    meta = [];
    active = -1;
    invoke("menu_closed").catch(() => {});
  };

  if (run) {
    // Explicit pick: the action fires at once and the ring drops without a
    // reverse cascade.
    stage.style.transition = "none";
    stage.classList.remove("open");
    closeTimer = window.setTimeout(finish, 0);
    return;
  }

  // Dismiss (release in the hub / Esc): reverse cascade, at most 180 ms.
  const n = items.length;
  const total = Math.min(180, Math.max(100, cfg?.appearance.zoomMs ?? 220));
  const stepMs = n > 0 ? total / n : total;
  const nodes = wheel.querySelectorAll<SVGGElement>(".slot > .node");
  nodes.forEach((el, i) => {
    const order = n > 0 ? n - 1 - i : 0;
    el.style.setProperty("--delay", `${(order * stepMs).toFixed(1)}ms`);
    el.style.setProperty("--dur", `${stepMs.toFixed(1)}ms`);
  });
  stage.classList.remove("open");
  stage.classList.add("closing");
  closeTimer = window.setTimeout(finish, Math.min(200, total + stepMs));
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
  if (closeTimer) {
    window.clearTimeout(closeTimer);
    closeTimer = 0;
  }
  if (revealRaf) {
    cancelAnimationFrame(revealRaf);
    revealRaf = 0;
  }
  isClosing = false;
  isOpen = true;
  active = -1;
  meta = [];
  stage.classList.remove("open");
  stage.classList.remove("closing");
  wheel.innerHTML = "";
  pointerAngle = 0;
  pointerLast = 0;

  const scale = payload.scale && payload.scale > 0.5 ? payload.scale : 1;
  const wantW = monW / scale;
  let tries = 0;

  const layout = () => {
    if (!isOpen) return;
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
    // Start the cascade in the next frame so the freshly rendered collapsed
    // ring is committed first; otherwise the first open skips the animation.
    if (revealRaf) cancelAnimationFrame(revealRaf);
    revealRaf = requestAnimationFrame(() => {
      revealRaf = 0;
      if (!isOpen || isClosing) return;
      stage.classList.add("open");
      if (!pointerRaf) pointerRaf = requestAnimationFrame(pointerLoop);
    });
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

window.addEventListener("error", (e) => {
  invoke("log_js", { msg: `${e.message} @${e.filename}:${e.lineno}:${e.colno}` }).catch(() => {});
});
window.addEventListener("unhandledrejection", (e) => {
  invoke("log_js", { msg: "rejection: " + String((e as PromiseRejectionEvent).reason) }).catch(() => {});
});



