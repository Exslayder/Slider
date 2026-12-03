import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./fonts.css";
import { applyDom, t, type Key } from "./i18n";
import type { Config, Kind, Slot } from "./types";

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;

const MOUSE_KEY: Record<string, Key> = {
  right: "mouse.right",
  middle: "mouse.middle",
  left: "mouse.left",
  x1: "mouse.x1",
  x2: "mouse.x2",
};

const SHORT_KEY: Record<string, Key> = {
  right: "short.right",
  middle: "short.middle",
  left: "short.left",
  x1: "short.x1",
  x2: "short.x2",
};

const VK_NAME: Record<number, string> = {
  8: "Backspace",
  9: "Tab",
  13: "Enter",
  16: "Shift",
  17: "Ctrl",
  18: "Alt",
  19: "Pause",
  20: "CapsLock",
  27: "Esc",
  33: "Page Up",
  34: "Page Down",
  35: "End",
  36: "Home",
  37: "←",
  38: "↑",
  39: "→",
  40: "↓",
  44: "Print Screen",
  45: "Insert",
  46: "Delete",
  91: "Win",
  106: "Num *",
  107: "Num +",
  109: "Num −",
  110: "Num .",
  111: "Num /",
  144: "NumLock",
  186: ";",
  187: "=",
  188: ",",
  189: "-",
  190: ".",
  191: "/",
  192: "`",
  219: "[",
  220: "\\",
  221: "]",
  222: "'",
};

const ACCENTS = ["#3ce0c8", "#7aa7ff", "#b28dff", "#ff7a90", "#ffb454", "#9ee06a"];

const PAGES: Record<string, { title: Key; sub: Key }> = {
  general: { title: "page.general.title", sub: "page.general.sub" },
  ring: { title: "page.ring.title", sub: "page.ring.sub" },
  look: { title: "page.look.title", sub: "page.look.sub" },
  about: { title: "page.about.title", sub: "page.about.sub" },
};

const ICON_CHECK =
  '<svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.2 8.4 6.4 11.6 12.8 4.8"/></svg>';
const ICON_ALERT =
  '<svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M8 4.2v4.6"/><circle cx="8" cy="11.7" r=".9" fill="currentColor" stroke="none"/></svg>';

let cfg: Config;
let saveTimer = 0;
let iconSeq = 0;
let capturing = false;
let currentPage = "general";

/* ── Small helpers ───────────────────────────────────────── */

function uid(): string {
  return "s" + Math.random().toString(36).slice(2, 9);
}

function vkName(code: number): string {
  if (code === 32) return t(cfg.language, "vk.space");
  if (code === 92) return t(cfg.language, "vk.winRight");
  if (code === 93) return t(cfg.language, "vk.menu");
  if (VK_NAME[code]) return VK_NAME[code];
  if (code >= 112 && code <= 123) return `F${code - 111}`;
  if (code >= 96 && code <= 105) return `Num ${code - 96}`;
  if (code >= 65 && code <= 90) return String.fromCharCode(code);
  if (code >= 48 && code <= 57) return String.fromCharCode(code);
  return t(cfg.language, "vk.key", { n: code });
}

function triggerLabel(): string {
  const trig = cfg.trigger;
  const mouse = MOUSE_KEY[trig.code];
  if (mouse) return t(cfg.language, mouse);
  if (trig.code.startsWith("vk:")) return vkName(parseInt(trig.code.slice(3), 10) || 0);
  return trig.label || trig.code;
}

function shortTrigger(): string {
  const trig = cfg.trigger;
  const short = SHORT_KEY[trig.code];
  if (short) return t(cfg.language, short);
  if (trig.code.startsWith("vk:")) return vkName(parseInt(trig.code.slice(3), 10) || 0);
  return trig.label || trig.code;
}

function inkFor(hex: string): string {
  const n = parseInt(hex.replace("#", ""), 16);
  if (Number.isNaN(n)) return "#06110f";
  const r = ((n >> 16) & 255) / 255;
  const g = ((n >> 8) & 255) / 255;
  const b = (n & 255) / 255;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.55 ? "#06110f" : "#ffffff";
}

function applyAccent() {
  const root = document.documentElement.style;
  root.setProperty("--accent", cfg.appearance.accent);
  root.setProperty("--accent-ink", inkFor(cfg.appearance.accent));
  root.setProperty("--accent-hover", `color-mix(in srgb, ${cfg.appearance.accent} 84%, #fff)`);
}

/* ── Toasts ──────────────────────────────────────────────── */

const toastHost = $("toasts");

function toast(text: string, kind: "ok" | "error" = "ok") {
  const el = document.createElement("div");
  el.className = `toast toast-${kind}`;
  el.innerHTML = kind === "error" ? ICON_ALERT : ICON_CHECK;
  const span = document.createElement("span");
  span.textContent = text;
  el.append(span);
  toastHost.append(el);

  while (toastHost.children.length > 3) toastHost.firstElementChild?.remove();

  window.setTimeout(() => {
    el.classList.add("is-out");
    window.setTimeout(() => el.remove(), 240);
  }, 2000);
}

const ERROR_KEYS: Record<string, Key> = {
  empty_target: "err.emptyTarget",
  exec_failed: "err.execFailed",
  autostart_write: "err.autostartWrite",
  autostart_delete: "err.autostartDelete",
  open_failed: "err.openFailed",
};

// Backend errors are stable codes; OS errors stay as they are.
function toastError(e: unknown) {
  const raw = String(e);
  const key = ERROR_KEYS[raw];
  const lang = cfg ? cfg.language : "ru";
  toast(key ? t(lang, key) : t(lang, "toast.error", { msg: raw }), "error");
}

/* ── Persist ─────────────────────────────────────────────── */
function save(delay = 350) {
  window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(persist, delay);
}

async function persist() {
  try {
    await invoke("save_config", { cfg });
    renderStatus();
  } catch (e) {
    toastError(e);
  }
}

/* ── Controls ────────────────────────────────────────────── */

function syncSwitch(id: string, on: boolean) {
  const el = $<HTMLButtonElement>(id);
  el.classList.toggle("on", on);
  el.setAttribute("aria-checked", String(on));
}

function bindSwitch(id: string, get: () => boolean, set: (v: boolean) => void) {
  $<HTMLButtonElement>(id).addEventListener("click", () => {
    const next = !get();
    set(next);
    syncSwitch(id, next);
    save(80);
  });
}

function rangeFill(input: HTMLInputElement) {
  const min = Number(input.min);
  const max = Number(input.max);
  const value = Number(input.value);
  const pct = max > min ? ((value - min) / (max - min)) * 100 : 0;
  input.style.setProperty("--fill", pct.toFixed(2));
}

function bindRange(id: string, outId: string, format: (v: number) => string, set: (v: number) => void) {
  const input = $<HTMLInputElement>(id);
  const out = $(outId);
  input.addEventListener("input", () => {
    const value = Number(input.value);
    set(value);
    out.textContent = format(value);
    rangeFill(input);
    save();
  });
}

function syncRange(id: string, outId: string, format: (v: number) => string) {
  const input = $<HTMLInputElement>(id);
  $(outId).textContent = format(Number(input.value));
  rangeFill(input);
}

/* ── Top nav ─────────────────────────────────────────────── */

interface Spring {
  x: number;
  t: number;
  v: number;
  k: number;
  c: number;
}

const spring = (x = 0, k = 600, c = 44): Spring => ({ x, t: x, v: 0, k, c });

function stepSpring(s: Spring, dt: number) {
  const accel = -s.k * (s.x - s.t) - s.c * s.v;
  s.v += accel * dt;
  s.x += s.v * dt;
}

const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

const nav = (() => {
  const root = $("nav");
  const toggle = $<HTMLButtonElement>("nav-toggle");
  const tabs = $("nav-tabs");
  const pill = $("nav-pill");
  const buttons = [...tabs.querySelectorAll<HTMLButtonElement>("button[data-page]")];

  const left = spring();
  const right = spring();
  let raf = 0;
  let last = 0;
  let ready = false;
  let open = false;
  let pinned = false;
  let closeTimer = 0;

  const render = () => {
    const width = Math.max(right.x - left.x, 24);
    pill.style.width = `${width}px`;
    pill.style.transform = `translate3d(${left.x}px, 0, 0)`;
  };

  const loop = (now: number) => {
    const dt = Math.min((now - last) / 1000, 1 / 30);
    last = now;
    stepSpring(left, dt);
    stepSpring(right, dt);
    render();
    const settled =
      Math.abs(left.x - left.t) < 0.12 &&
      Math.abs(left.v) < 0.12 &&
      Math.abs(right.x - right.t) < 0.12 &&
      Math.abs(right.v) < 0.12;
    raf = settled ? 0 : requestAnimationFrame(loop);
  };

  const kick = () => {
    if (raf) return;
    last = performance.now();
    raf = requestAnimationFrame(loop);
  };

  const layoutPill = (snap: boolean) => {
    const active = buttons.find((b) => b.getAttribute("aria-selected") === "true") || buttons[0];
    if (!active) return;
    const targetLeft = active.offsetLeft;
    const targetRight = targetLeft + active.offsetWidth;

    if (!ready || snap || reducedMotion) {
      left.x = left.t = targetLeft;
      right.x = right.t = targetRight;
      left.v = right.v = 0;
      render();
      ready = true;
      return;
    }

    const from = (left.x + right.x) / 2;
    const to = (targetLeft + targetRight) / 2;
    if (Math.abs(to - from) < 0.5 && Math.abs(left.t - targetLeft) < 0.5) return;

    // The edge facing the move leads, the tail trails: the pill stretches.
    if (to > from) {
      left.k = 150;
      left.c = 16;
      right.k = 640;
      right.c = 38;
    } else {
      left.k = 640;
      left.c = 38;
      right.k = 150;
      right.c = 16;
    }
    left.t = targetLeft;
    right.t = targetRight;
    kick();
  };

  const layoutWidth = (animate: boolean) => {
    const target = open ? tabs.scrollWidth + 8 : toggle.offsetWidth + 8;
    if (!animate) {
      root.style.transition = "none";
      root.style.width = `${target}px`;
      void root.offsetWidth;
      root.style.transition = "";
      return;
    }
    root.style.width = `${target}px`;
  };

  const setOpen = (next: boolean) => {
    if (open === next) return;
    open = next;
    root.classList.toggle("open", open);
    toggle.setAttribute("aria-expanded", String(open));
    tabs.setAttribute("aria-hidden", String(!open));
    buttons.forEach((b) => (b.tabIndex = open ? 0 : -1));
    layoutWidth(true);
    if (open) layoutPill(true);
  };

  const cancelClose = () => {
    if (closeTimer) {
      window.clearTimeout(closeTimer);
      closeTimer = 0;
    }
  };

  const scheduleClose = () => {
    cancelClose();
    closeTimer = window.setTimeout(() => {
      closeTimer = 0;
      if (!pinned) setOpen(false);
    }, 480);
  };

  root.addEventListener("pointerenter", (e) => {
    if (e.pointerType !== "mouse") return;
    cancelClose();
    setOpen(true);
  });

  root.addEventListener("pointerleave", (e) => {
    if (e.pointerType === "mouse") scheduleClose();
  });

  toggle.addEventListener("click", () => {
    cancelClose();
    if (pinned) {
      pinned = false;
      setOpen(false);
    } else {
      pinned = true;
      setOpen(true);
    }
  });

  window.addEventListener(
    "pointerdown",
    (e) => {
      if (!open) return;
      if (!root.contains(e.target as Node)) {
        pinned = false;
        setOpen(false);
      }
    },
    true,
  );

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && open) {
      pinned = false;
      setOpen(false);
    }
  });

  window.addEventListener("resize", () => layoutWidth(false));

  return {
    buttons,
    refresh(snap = false) {
      layoutPill(snap);
    },
    measure: () => layoutWidth(false),
  };
})();

/* ── Pages ───────────────────────────────────────────────── */

function showPage(id: string) {
  const page = PAGES[id] ? id : "general";
  currentPage = page;
  document.querySelectorAll<HTMLElement>(".page-body").forEach((section) => {
    section.hidden = section.dataset.page !== page;
  });
  nav.buttons.forEach((b) => b.setAttribute("aria-selected", String(b.dataset.page === page)));
  $("page-title").textContent = t(cfg.language, PAGES[page].title);
  $("page-sub").textContent = t(cfg.language, PAGES[page].sub);
  nav.refresh();
  document.querySelector<HTMLElement>(".content")!.scrollTop = 0;
  if (history.replaceState) history.replaceState(null, "", `#${page}`);
}

/* ── Rubber segmented ────────────────────────────────────── */

const lang = (() => {
  const root = $("lang");
  const inner = root.querySelector<HTMLElement>(".rubber-inner")!;
  const pill = root.querySelector<HTMLElement>(".rubber-pill")!;
  const topRow = root.querySelector<HTMLElement>(".rubber-row.top")!;
  const buttons = [...root.querySelectorAll<HTMLButtonElement>(".rubber-row.base button")];

  const left = spring();
  const right = spring();
  let raf = 0;
  let last = 0;
  let ready = false;

  const render = () => {
    const width = Math.max(right.x - left.x, 24);
    pill.style.width = `${width}px`;
    pill.style.transform = `translate3d(${left.x}px, 0, 0)`;
    const rightGap = Math.max(0, inner.clientWidth - (left.x + width));
    topRow.style.clipPath = `inset(0 ${rightGap}px 0 ${Math.max(0, left.x)}px round 16px)`;
  };

  const loop = (now: number) => {
    const dt = Math.min((now - last) / 1000, 1 / 30);
    last = now;
    stepSpring(left, dt);
    stepSpring(right, dt);
    render();
    const settled =
      Math.abs(left.x - left.t) < 0.12 &&
      Math.abs(left.v) < 0.12 &&
      Math.abs(right.x - right.t) < 0.12 &&
      Math.abs(right.v) < 0.12;
    raf = settled ? 0 : requestAnimationFrame(loop);
  };

  const layout = (snap: boolean) => {
    const index = buttons.findIndex((b) => b.getAttribute("aria-checked") === "true");
    const active = buttons[index] || buttons[0];
    if (!active) return;
    const targetLeft = active.offsetLeft;
    const targetRight = targetLeft + active.offsetWidth;

    if (!ready || snap || reducedMotion) {
      left.x = left.t = targetLeft;
      right.x = right.t = targetRight;
      left.v = right.v = 0;
      render();
      if (!ready) pill.style.opacity = "1";
      ready = true;
      return;
    }

    const from = (left.x + right.x) / 2;
    const to = (targetLeft + targetRight) / 2;
    if (Math.abs(to - from) < 0.5) return;

    if (to > from) {
      left.k = 150;
      left.c = 16;
      right.k = 640;
      right.c = 38;
    } else {
      left.k = 640;
      left.c = 38;
      right.k = 150;
      right.c = 16;
    }
    left.t = targetLeft;
    right.t = targetRight;
    if (raf) return;
    last = performance.now();
    raf = requestAnimationFrame(loop);
  };

  root.addEventListener("click", (e) => {
    const btn = (e.target as HTMLElement).closest<HTMLButtonElement>(".rubber-row.base button");
    if (!btn) return;
    const next = btn.dataset.value as "ru" | "en";
    if (next === cfg.language) return;
    buttons.forEach((b) => b.setAttribute("aria-checked", String(b === btn)));
    cfg.language = next;
    applyDom(cfg.language);
    renderAll();
    showPage(currentPage);
    save(60);
  });

  window.addEventListener("resize", () => layout(true));

  return { refresh: () => layout(false), snap: () => layout(true) };
})();

/* ── Rendering ───────────────────────────────────────────── */

function renderStatus() {
  $("trigger-hint").textContent = t(cfg.language, "hint", {
    short: shortTrigger(),
    ms: cfg.trigger.holdMs,
  });
}

function renderGeneral() {
  syncSwitch("enabled", cfg.enabled);
  syncSwitch("swallow", cfg.trigger.swallow);
  syncSwitch("fullscreen", cfg.behavior.disableInFullscreen);
  syncSwitch("autostart", cfg.behavior.autostart);
  $<HTMLInputElement>("hold").value = String(cfg.trigger.holdMs);
  syncRange("hold", "hold-val", (v) => t(cfg.language, "unit.ms", { value: v }));
  $("trigger-name").textContent = triggerLabel();
  $("trigger-action").textContent = t(cfg.language, "capture.assign");
  lang.refresh();
  renderStatus();
}

function renderLook() {
  $<HTMLInputElement>("ringscale").value = String(Math.round((cfg.appearance.ringScale ?? 1) * 100));
  syncRange("ringscale", "ringscale-val", (v) => t(cfg.language, "unit.percent", { value: v }));
  $<HTMLInputElement>("radius").value = String(cfg.appearance.radius);
  syncRange("radius", "radius-val", String);
  $<HTMLInputElement>("dead").value = String(cfg.appearance.deadZone);
  syncRange("dead", "dead-val", String);
  $<HTMLInputElement>("iconsize").value = String(cfg.appearance.iconSize);
  syncRange("iconsize", "iconsize-val", String);
  $<HTMLInputElement>("zoom").value = String(cfg.appearance.zoomMs);
  syncRange("zoom", "zoom-val", (v) => t(cfg.language, "unit.ms", { value: v }));
  $<HTMLInputElement>("pspeed").value = String(cfg.appearance.pointerSpeed);
  syncRange("pspeed", "pspeed-val", (v) => t(cfg.language, "unit.speed", { value: v.toFixed(1) }));
  syncSwitch("center-icon", cfg.appearance.showCenterIcon);
  syncSwitch("center-caption", cfg.appearance.showCenterCaption);
  $<HTMLInputElement>("accent").value = cfg.appearance.accent;
  renderSwatches();
}

function renderSwatches() {
  const wrap = $("swatches");
  wrap.innerHTML = "";
  for (const color of ACCENTS) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "swatch" + (cfg.appearance.accent.toLowerCase() === color ? " on" : "");
    b.style.background = color;
    b.title = color;
    b.setAttribute("aria-label", `${t(cfg.language, "look.color")} ${color}`);
    b.addEventListener("click", () => {
      cfg.appearance.accent = color;
      applyAccent();
      renderLook();
      save(120);
    });
    wrap.appendChild(b);
  }
}

function iconFallback(slot: Slot): string {
  return (slot.label.trim() || "?").slice(0, 2).toUpperCase();
}

function iconPath(slot: Slot): string {
  const custom = (slot.icon || "").trim();
  if (custom) return custom;
  return slot.kind === "url" ? "" : slot.target.trim();
}

function setIco(el: HTMLElement, slot: Slot) {
  const token = String(++iconSeq);
  el.dataset.token = token;
  el.textContent = iconFallback(slot);
  el.style.backgroundImage = "";
  const path = iconPath(slot);
  if (!path) return;
  invoke<string | null>("icon_data_url", { path })
    .then((url) => {
      if (!url || el.dataset.token !== token) return;
      el.textContent = "";
      el.style.backgroundImage = `url("${url}")`;
    })
    .catch(() => {});
}

function slotCard(slot: Slot, index: number): HTMLElement {
  const card = document.createElement("div");
  card.className = "slot";
  const n = index + 1;

  const top = document.createElement("div");
  top.className = "slot-top";

  const icoWrap = document.createElement("div");
  icoWrap.className = "slot-ico-wrap";

  const ico = document.createElement("button");
  ico.type = "button";
  ico.className = "slot-ico";
  ico.title = t(cfg.language, "slot.icon");
  ico.setAttribute("aria-label", t(cfg.language, "slot.iconAria", { n }));
  setIco(ico, slot);
  ico.addEventListener("click", async () => {
    try {
      const path = await invoke<string | null>("pick_path", { kind: "image" });
      if (!path) return;
      slot.icon = path;
      save(50);
      renderSlots();
    } catch (e) {
      toastError(e);
    }
  });
  icoWrap.append(ico);

  if (slot.icon) {
    const clear = document.createElement("button");
    clear.type = "button";
    clear.className = "slot-ico-clear";
    clear.title = t(cfg.language, "slot.iconClear");
    clear.setAttribute("aria-label", t(cfg.language, "slot.iconClear"));
    clear.innerHTML =
      '<svg viewBox="0 0 12 12" width="9" height="9" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M3 3l6 6M9 3l-6 6"/></svg>';
    clear.addEventListener("click", () => {
      slot.icon = undefined;
      save(50);
      renderSlots();
    });
    icoWrap.append(clear);
  }

  const title = document.createElement("input");
  title.className = "input slot-title";
  title.placeholder = t(cfg.language, "slot.sector", { n });
  title.value = slot.label;
  title.setAttribute("aria-label", t(cfg.language, "slot.name", { n }));
  title.addEventListener("input", () => {
    slot.label = title.value;
    if (!ico.style.backgroundImage) ico.textContent = iconFallback(slot);
    save();
  });

  const kind = document.createElement("select");
  kind.className = "input slot-kind";
  kind.setAttribute("aria-label", t(cfg.language, "slot.kind", { n }));
  for (const k of ["app", "file", "folder", "url"] as Kind[]) {
    const option = document.createElement("option");
    option.value = k;
    option.textContent = t(cfg.language, `kind.${k}` as Key);
    kind.appendChild(option);
  }
  kind.value = slot.kind;
  kind.addEventListener("change", () => {
    slot.kind = kind.value as Kind;
    setIco(ico, slot);
    save();
  });

  const remove = document.createElement("button");
  remove.className = "icon-btn danger";
  remove.type = "button";
  remove.title = t(cfg.language, "slot.remove", { n });
  remove.setAttribute("aria-label", t(cfg.language, "slot.remove", { n }));
  remove.innerHTML =
    '<svg viewBox="0 0 16 16" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="M4.2 4.2l7.6 7.6M11.8 4.2l-7.6 7.6"/></svg>';
  remove.addEventListener("click", () => {
    cfg.ring.slots.splice(index, 1);
    renderSlots();
    save(60);
  });

  top.append(icoWrap, title, kind, remove);

  const row = document.createElement("div");
  row.className = "slot-path";

  const target = document.createElement("input");
  target.className = "input";
  target.placeholder = t(cfg.language, slot.kind === "url" ? "slot.url.ph" : "slot.path.ph");
  target.value = slot.target;
  target.setAttribute("aria-label", t(cfg.language, "slot.path", { n }));
  let iconTimer = 0;
  target.addEventListener("input", () => {
    slot.target = target.value;
    save();
    window.clearTimeout(iconTimer);
    iconTimer = window.setTimeout(() => setIco(ico, slot), 700);
  });

  const pick = document.createElement("button");
  pick.type = "button";
  pick.className = "btn";
  pick.textContent = t(cfg.language, "slot.browse");
  pick.addEventListener("click", async () => {
    try {
      const path = await invoke<string | null>("pick_path", {
        kind: slot.kind === "folder" ? "folder" : "file",
      });
      if (!path) return;
      slot.target = path;
      target.value = path;
      if (!slot.label) {
        title.value = path.split("\\").pop() || path;
        slot.label = title.value;
      }
      save(50);
      setIco(ico, slot);
    } catch (e) {
      toastError(e);
    }
  });

  row.append(target, pick);

  card.append(top, row);
  return card;
}

function renderSlots() {
  const host = $("slots");
  host.innerHTML = "";
  cfg.ring.slots.forEach((slot, i) => host.appendChild(slotCard(slot, i)));
  if (!cfg.ring.slots.some((s) => s.target && s.target.trim())) {
    const note = document.createElement("p");
    note.className = "muted small slots-note";
    note.textContent = t(cfg.language, "ring.empty");
    host.appendChild(note);
  }
}

function renderAll() {
  applyAccent();
  renderGeneral();
  renderSlots();
  renderLook();
  renderUpdateState();
}

/* ── Trigger capture ─────────────────────────────────────── */

function startCapture() {
  capturing = true;
  $("trigger-btn").classList.add("capturing");
  $("trigger-name").textContent = t(cfg.language, "capture.press");
  $("trigger-action").textContent = t(cfg.language, "capture.cancel");
}

function stopCapture() {
  capturing = false;
  $("trigger-btn").classList.remove("capturing");
  $("trigger-name").textContent = triggerLabel();
  $("trigger-action").textContent = t(cfg.language, "capture.assign");
}

function setTrigger(code: string, name?: string) {
  cfg.trigger.code = code;
  if (name) cfg.trigger.label = name;
  stopCapture();
  renderGeneral();
  save(80);
}

/* ── Binding ─────────────────────────────────────────────── */

function bind() {
  nav.buttons.forEach((btn) => {
    btn.addEventListener("click", () => showPage(btn.dataset.page!));
  });

  bindSwitch("enabled", () => cfg.enabled, (v) => {
    cfg.enabled = v;
    renderStatus();
  });
  bindSwitch("swallow", () => cfg.trigger.swallow, (v) => (cfg.trigger.swallow = v));
  bindSwitch(
    "fullscreen",
    () => cfg.behavior.disableInFullscreen,
    (v) => (cfg.behavior.disableInFullscreen = v),
  );
  bindSwitch("autostart", () => cfg.behavior.autostart, (v) => (cfg.behavior.autostart = v));

  bindRange("hold", "hold-val", (v) => t(cfg.language, "unit.ms", { value: v }), (v) => {
    cfg.trigger.holdMs = v;
    renderStatus();
  });
  bindRange("radius", "radius-val", String, (v) => (cfg.appearance.radius = v));
  bindRange(
    "ringscale",
    "ringscale-val",
    (v) => t(cfg.language, "unit.percent", { value: v }),
    (v) => (cfg.appearance.ringScale = v / 100),
  );
  bindRange("dead", "dead-val", String, (v) => (cfg.appearance.deadZone = v));
  bindRange("iconsize", "iconsize-val", String, (v) => (cfg.appearance.iconSize = v));
  bindRange("zoom", "zoom-val", (v) => t(cfg.language, "unit.ms", { value: v }), (v) => (cfg.appearance.zoomMs = v));
  bindRange(
    "pspeed",
    "pspeed-val",
    (v) => t(cfg.language, "unit.speed", { value: v.toFixed(1) }),
    (v) => (cfg.appearance.pointerSpeed = v),
  );

  bindSwitch("center-icon", () => cfg.appearance.showCenterIcon, (v) => (cfg.appearance.showCenterIcon = v));
  bindSwitch(
    "center-caption",
    () => cfg.appearance.showCenterCaption,
    (v) => (cfg.appearance.showCenterCaption = v),
  );

  $<HTMLInputElement>("accent").addEventListener("input", (e) => {
    cfg.appearance.accent = (e.target as HTMLInputElement).value;
    applyAccent();
    renderSwatches();
    save(200);
  });

  $("trigger-btn").addEventListener("click", () => {
    if (capturing) stopCapture();
    else startCapture();
  });

  window.addEventListener(
    "mousedown",
    (e) => {
      if (!capturing) return;
      e.preventDefault();
      e.stopPropagation();
      const code = ["left", "middle", "right", "x1", "x2"][e.button];
      if (code) setTrigger(code, t(cfg.language, MOUSE_KEY[code]));
    },
    true,
  );

  window.addEventListener(
    "keydown",
    (e) => {
      if (!capturing) return;
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        stopCapture();
        return;
      }
      const code = e.keyCode;
      if (!code) return;
      setTrigger(`vk:${code}`, vkName(code));
    },
    true,
  );

  window.addEventListener("contextmenu", (e) => {
    if (capturing) e.preventDefault();
  });

  window.addEventListener("blur", () => {
    if (capturing) stopCapture();
  });

  $("add-slot").addEventListener("click", () => {
    if (cfg.ring.slots.length >= 12) {
      toast(t(cfg.language, "toast.maxSector"), "error");
      return;
    }
    cfg.ring.slots.push({ id: uid(), label: "", kind: "app", target: "" });
    renderSlots();
    save(60);
  });

  $("open-config").addEventListener("click", () => {
    invoke("open_config_dir").catch((e) => toastError(e));
  });

  $("reset").addEventListener("click", async () => {
    if (!window.confirm(t(cfg.language, "toast.resetConfirm"))) return;
    try {
      cfg = await invoke<Config>("reset_config");
      applyDom(cfg.language);
      renderAll();
      showPage(currentPage);
      toast(t(cfg.language, "toast.reset"));
    } catch (e) {
      toastError(e);
    }
  });

  // A pending debounce must not be lost when the window is left or hidden.
  const flush = () => {
    if (!saveTimer) return;
    window.clearTimeout(saveTimer);
    saveTimer = 0;
    void persist();
  };
  window.addEventListener("blur", flush);
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") flush();
  });
}

/* ── Spotlight ───────────────────────────────────────────── */

function installSpotlight() {
  if (reducedMotion) return;
  let frame = 0;
  let last: PointerEvent | null = null;

  window.addEventListener(
    "pointermove",
    (e) => {
      last = e;
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        if (!last) return;
        const card = (last.target as Element | null)?.closest?.(".card");
        if (!(card instanceof HTMLElement)) return;
        const rect = card.getBoundingClientRect();
        card.style.setProperty("--mx", `${last.clientX - rect.left}px`);
        card.style.setProperty("--my", `${last.clientY - rect.top}px`);
      });
    },
    { passive: true },
  );
}

/* ── Updates ─────────────────────────────────────────────── */

type UpdateReport = {
  current: string;
  latest: string | null;
  notes: string | null;
  error: string | null;
  portable: boolean;
  url: string;
};

type UpdateStatus = {
  phase: string;
  version: string | null;
  percent: number | null;
  error: string | null;
};

const RING_LENGTH = 94.25;
let updateReport: UpdateReport | null = null;
let updateBusy = false;

function renderUpdateState() {
  const state = $("update-state");
  const btn = $<HTMLButtonElement>("check-update");
  if (!state || !btn) return;
  const lang = cfg.language;
  const report = updateReport;
  btn.disabled = updateBusy;

  if (updateBusy) {
    state.textContent = t(lang, "about.checking");
    btn.textContent = t(lang, "about.check");
  } else if (!report) {
    state.textContent = t(lang, "about.notChecked");
    btn.textContent = t(lang, "about.check");
  } else if (report.error) {
    state.textContent = t(lang, "about.checkFailed");
    btn.textContent = t(lang, "about.check");
  } else if (!report.latest) {
    state.textContent = t(lang, "about.upToDate", { version: report.current });
    btn.textContent = t(lang, "about.check");
  } else {
    state.textContent = t(
      lang,
      report.portable ? "about.availablePortable" : "about.available",
      { version: report.latest },
    );
    btn.textContent = t(lang, report.portable ? "about.download" : "about.update");
  }
}

async function checkUpdates() {
  if (updateBusy) return;
  updateBusy = true;
  renderUpdateState();
  try {
    updateReport = await invoke<UpdateReport>("check_updates");
  } catch (e) {
    updateReport = {
      current: "",
      latest: null,
      notes: null,
      error: String(e),
      portable: false,
      url: "",
    };
  } finally {
    updateBusy = false;
    renderUpdateState();
  }
}

function showUpdateIsland(percent: number, subtitle: string) {
  const island = $("update-island");
  const ring = $("update-ring") as unknown as SVGCircleElement;
  island.hidden = false;
  island.classList.remove("is-out");
  $("update-sub").textContent = subtitle;
  $("update-pct").textContent = `${percent}%`;
  ring.style.strokeDashoffset = String(RING_LENGTH * (1 - percent / 100));
  document.body.classList.add("has-update");
}

function hideUpdateIsland() {
  const island = $("update-island");
  island.classList.add("is-out");
  window.setTimeout(() => {
    island.hidden = true;
    island.classList.remove("is-out");
    document.body.classList.remove("has-update");
  }, 260);
}

function onUpdateStatus(status: UpdateStatus) {
  const lang = cfg.language;
  if (status.phase === "downloading") {
    const percent = Math.max(0, Math.min(100, Math.round(status.percent ?? 0)));
    showUpdateIsland(
      percent,
      status.version ? `v${status.version}` : t(lang, "update.downloading"),
    );
  } else if (status.phase === "installing") {
    showUpdateIsland(100, t(lang, "update.installing"));
  } else if (status.phase === "error") {
    hideUpdateIsland();
    toast(`${t(lang, "update.error")}: ${status.error ?? ""}`, "error");
  } else if (status.phase === "none") {
    void checkUpdates();
  }
}

async function onUpdateClick() {
  const report = updateReport;
  if (!report || report.error || !report.latest) {
    await checkUpdates();
    return;
  }
  if (report.portable) {
    if (report.url) {
      await invoke("open_url", { url: report.url }).catch(toastError);
    }
    return;
  }
  const btn = $<HTMLButtonElement>("check-update");
  btn.disabled = true;
  try {
    await invoke("install_update");
  } catch (e) {
    btn.disabled = false;
    if (String(e) === "no_update") {
      await checkUpdates();
    } else {
      toast(`${t(cfg.language, "update.error")}: ${String(e)}`, "error");
    }
  }
}

function initUpdates() {
  $("check-update").addEventListener("click", () => void onUpdateClick());
  void listen<UpdateStatus>("update-status", (event) => onUpdateStatus(event.payload));
}

/* ── Boot ────────────────────────────────────────────────── */

async function boot() {
  bind();
  installSpotlight();

  const fonts = Promise.race([
    document.fonts ? document.fonts.ready : Promise.resolve(),
    new Promise((resolve) => window.setTimeout(resolve, 1200)),
  ]);

  cfg = await invoke<Config>("get_config");
  applyDom(cfg.language);
  renderAll();
  initUpdates();

  const hash = (location.hash || "").replace("#", "");
  showPage(PAGES[hash] ? hash : "general");

  $("app").hidden = false;
  $("splash").classList.add("is-done");
  window.setTimeout(() => $("splash").remove(), 320);

  nav.refresh(true);
  nav.measure();

  await fonts;
  nav.measure();
  lang.snap();

  try {
    const status = await invoke<{ version: string; configPath: string; autostart: boolean }>("get_status");
    $("version").textContent = status.version;
    $("cfg-path").textContent = status.configPath;
    if (status.autostart !== cfg.behavior.autostart) {
      cfg.behavior.autostart = status.autostart;
      syncSwitch("autostart", status.autostart);
    }
  } catch {
    /* status is cosmetic: keep the defaults */
  }

  void checkUpdates();
}

boot().catch((e) => {
  toastError(e);
  $("app").hidden = false;
  $("splash").remove();
});
