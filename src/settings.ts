import { invoke } from "@tauri-apps/api/core";
import { KIND_LABEL, type Config, type Kind, type Slot } from "./types";

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;

const slotsEl = $("slots");
const toast = $("toast");
const triggerBtn = $<HTMLButtonElement>("trigger-btn");
const triggerName = $("trigger-name");
const triggerHint = $("trigger-hint");

const MOUSE_NAME: Record<string, string> = {
  right: "Правая кнопка мыши",
  middle: "Средняя кнопка мыши",
  left: "Левая кнопка мыши",
  x1: "Боковая кнопка X1",
  x2: "Боковая кнопка X2",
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
  32: "Пробел",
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
  92: "Win (правый)",
  93: "Контекст",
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

const ACCENTS = ["#3ce0c8", "#7aa7ff", "#ffb454", "#ff7a90", "#b28dff", "#9ee06a"];

let cfg: Config;
let saveTimer = 0;
let iconSeq = 0;
let capturing = false;

function uid(): string {
  return "s" + Math.random().toString(36).slice(2, 9);
}

function label(slot: Slot): string {
  return cfg.language === "en" ? slot.labelEn || slot.label : slot.label || slot.labelEn || "";
}

function vkName(code: number): string {
  if (VK_NAME[code]) return VK_NAME[code];
  if (code >= 112 && code <= 123) return `F${code - 111}`;
  if (code >= 96 && code <= 105) return `Num ${code - 96}`;
  if (code >= 65 && code <= 90) return String.fromCharCode(code);
  if (code >= 48 && code <= 57) return String.fromCharCode(code);
  return `Клавиша ${code}`;
}

function triggerLabel(): string {
  const t = cfg.trigger;
  if (MOUSE_NAME[t.code]) return MOUSE_NAME[t.code];
  if (t.code.startsWith("vk:")) {
    return t.label || vkName(parseInt(t.code.slice(3), 10) || 0);
  }
  return t.code;
}

function applyAccent() {
  document.documentElement.style.setProperty("--accent", cfg.appearance.accent);
}

function save(delay = 350) {
  window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(persist, delay);
}

async function persist() {
  try {
    await invoke("save_config", { cfg });
    applyAccent();
    renderStatus();
    showToast("Сохранено");
  } catch (e) {
    showToast("Ошибка: " + String(e));
  }
}

function showToast(text: string) {
  toast.textContent = text;
  toast.classList.add("on");
  window.setTimeout(() => toast.classList.remove("on"), 1200);
}

const SHORT: Record<string, string> = {
  right: "ПКМ",
  middle: "СКМ",
  left: "ЛКМ",
  x1: "X1",
  x2: "X2",
};

function shortTrigger(): string {
  const t = cfg.trigger;
  if (SHORT[t.code]) return SHORT[t.code];
  if (t.code.startsWith("vk:")) return t.label || "клавиша";
  return t.label || t.code;
}

function renderStatus() {
  const statusEl = $("status");
  const enabled = cfg.enabled;
  statusEl.classList.toggle("off", !enabled);
  $("status-text").textContent = enabled ? "меню включено" : "меню выключено";
  triggerHint.textContent = `${shortTrigger()} · удержание ${cfg.trigger.holdMs} мс`;
}

function renderGeneral() {
  $<HTMLInputElement>("enabled").checked = cfg.enabled;
  $<HTMLInputElement>("hold").value = String(cfg.trigger.holdMs);
  $("hold-val").textContent = `${cfg.trigger.holdMs} мс`;
  $<HTMLInputElement>("swallow").checked = cfg.trigger.swallow;
  $<HTMLInputElement>("fullscreen").checked = cfg.behavior.disableInFullscreen;
  $<HTMLInputElement>("autostart").checked = cfg.behavior.autostart;
  $<HTMLSelectElement>("lang").value = cfg.language;
  triggerName.textContent = triggerLabel();
  renderStatus();
}

function iconFallback(slot: Slot): string {
  const t = label(slot).trim();
  return (t || "?").slice(0, 2).toUpperCase();
}

function setIco(el: HTMLElement, slot: Slot) {
  const seq = ++iconSeq;
  el.textContent = iconFallback(slot);
  el.style.backgroundImage = "";
  if (!slot.target || slot.kind === "url") return;
  invoke<string | null>("icon_data_url", { path: slot.target })
    .then((url) => {
      if (!url || seq > iconSeq + 200) return;
      el.textContent = "";
      el.style.backgroundImage = `url("${url}")`;
    })
    .catch(() => {});
}

function slotCard(slot: Slot, index: number): HTMLElement {
  const card = document.createElement("div");
  card.className = "slot";

  const top = document.createElement("div");
  top.className = "slot-top";

  const ico = document.createElement("div");
  ico.className = "ico";
  setIco(ico, slot);

  const title = document.createElement("input");
  title.className = "inp title";
  title.placeholder = `Сектор ${index + 1}`;
  title.value = slot.label;
  title.addEventListener("input", () => {
    slot.label = title.value;
    save();
  });

  const kind = document.createElement("select");
  kind.className = "inp kind";
  (["app", "file", "folder", "url"] as Kind[]).forEach((k) => {
    const o = document.createElement("option");
    o.value = k;
    o.textContent = KIND_LABEL[k].ru;
    kind.appendChild(o);
  });
  kind.value = slot.kind;
  kind.addEventListener("change", () => {
    slot.kind = kind.value as Kind;
    setIco(ico, slot);
    save();
  });

  const remove = document.createElement("button");
  remove.className = "icon-btn slot-remove";
  remove.type = "button";
  remove.title = "Удалить сектор";
  remove.textContent = "✕";
  remove.addEventListener("click", () => {
    if (cfg.ring.slots.length <= 1) {
      showToast("Нужен хотя бы один сектор");
      return;
    }
    cfg.ring.slots.splice(index, 1);
    renderSlots();
    save(60);
  });

  top.append(ico, title, kind, remove);

  const row = document.createElement("div");
  row.className = "row";

  const target = document.createElement("input");
  target.className = "inp target";
  target.placeholder = slot.kind === "url" ? "https://… или ms-settings:" : "C:\\путь\\к\\файлу.exe";
  target.value = slot.target;
  let iconTimer = 0;
  target.addEventListener("input", () => {
    slot.target = target.value;
    save();
    window.clearTimeout(iconTimer);
    iconTimer = window.setTimeout(() => setIco(ico, slot), 700);
  });

  const pick = document.createElement("button");
  pick.className = "btn ghost";
  pick.textContent = "Обзор";
  pick.addEventListener("click", async () => {
    try {
      const p = await invoke<string | null>("pick_path", {
        kind: slot.kind === "folder" ? "folder" : "file",
      });
      if (p) {
        slot.target = p;
        target.value = p;
        if (!slot.label) title.value = p.split("\\").pop() || p;
        if (!slot.label) slot.label = title.value;
        save(50);
        setIco(ico, slot);
      }
    } catch (e) {
      showToast(String(e));
    }
  });
  row.append(target, pick);

  const tiny = document.createElement("div");
  tiny.className = "row tiny";

  const en = document.createElement("input");
  en.className = "inp en";
  en.placeholder = "English label";
  en.value = slot.labelEn || "";
  en.addEventListener("input", () => {
    slot.labelEn = en.value;
    save();
  });

  tiny.append(en);
  card.append(top, row, tiny);
  return card;
}

function renderSlots() {
  slotsEl.innerHTML = "";
  cfg.ring.slots.forEach((slot, i) => slotsEl.appendChild(slotCard(slot, i)));
  const add = document.createElement("button");
  add.className = "btn add-slot";
  add.type = "button";
  add.textContent = "+ Добавить сектор";
  add.addEventListener("click", () => {
    if (cfg.ring.slots.length >= 12) {
      showToast("Максимум 12 секторов");
      return;
    }
    cfg.ring.slots.push({ id: uid(), label: "", kind: "app", target: "" });
    renderSlots();
    save(60);
  });
  slotsEl.appendChild(add);
  const any = cfg.ring.slots.some((s) => s.target && s.target.trim());
  if (!any) {
    const note = document.createElement("div");
    note.className = "card intro empty-note";
    note.innerHTML =
      "<div class='card-head'><h2>Кольцо пустое</h2><p>Пока не добавлено ни одного действия, меню не будет открываться. Заполни путь у любого сектора.</p></div>";
    slotsEl.appendChild(note);
  }
}

function renderLook() {
  $<HTMLInputElement>("radius").value = String(cfg.appearance.radius);
  $("radius-val").textContent = String(cfg.appearance.radius);
  $<HTMLInputElement>("dead").value = String(cfg.appearance.deadZone);
  $("dead-val").textContent = String(cfg.appearance.deadZone);
  $<HTMLInputElement>("accent").value = cfg.appearance.accent;
  $<HTMLInputElement>("iconsize").value = String(cfg.appearance.iconSize);
  $("iconsize-val").textContent = String(cfg.appearance.iconSize);
  $<HTMLInputElement>("zoom").value = String(cfg.appearance.zoomMs);
  $("zoom-val").textContent = `${cfg.appearance.zoomMs} мс`;
  $<HTMLInputElement>("pspeed").value = String(cfg.appearance.pointerSpeed);
  $("pspeed-val").textContent = `×${cfg.appearance.pointerSpeed.toFixed(1)}`;
  $<HTMLInputElement>("center-icon").checked = cfg.appearance.showCenterIcon;
  $<HTMLInputElement>("center-caption").checked = cfg.appearance.showCenterCaption;
  renderSwatches();
}

function renderSwatches() {
  const wrap = $("swatches");
  wrap.innerHTML = "";
  for (const c of ACCENTS) {
    const b = document.createElement("button");
    b.className = "swatch" + (cfg.appearance.accent.toLowerCase() === c ? " on" : "");
    b.style.background = c;
    b.title = c;
    b.addEventListener("click", () => {
      cfg.appearance.accent = c;
      applyAccent();
      renderSwatches();
      renderLook();
      save(120);
    });
    wrap.appendChild(b);
  }
}

function startCapture() {
  capturing = true;
  triggerBtn.classList.add("capturing");
  triggerName.textContent = "Нажмите кнопку…";
  triggerBtn.querySelector("em")!.textContent = "Esc — отмена";
}

function stopCapture() {
  capturing = false;
  triggerBtn.classList.remove("capturing");
  triggerName.textContent = triggerLabel();
  triggerBtn.querySelector("em")!.textContent = "назначить";
}

function setTrigger(code: string, name?: string) {
  cfg.trigger.code = code;
  if (name) cfg.trigger.label = name;
  stopCapture();
  renderGeneral();
  save(80);
}

function bind() {
  $("tabs").addEventListener("click", (e) => {
    const btn = (e.target as HTMLElement).closest("button[data-tab]") as HTMLButtonElement | null;
    if (!btn) return;
    const tab = btn.dataset.tab!;
    document.querySelectorAll(".tabs button").forEach((b) => b.classList.toggle("on", b === btn));
    document.querySelectorAll(".panel").forEach((p) => p.classList.toggle("on", p.id === `tab-${tab}`));
    const titles: Record<string, string> = {
      general: "Общее",
      ring: "Кольцо",
      look: "Вид",
      about: "О программе",
    };
    $("page-title").textContent = titles[tab] || "Slider";
  });

  $<HTMLInputElement>("enabled").addEventListener("change", (e) => {
    cfg.enabled = (e.target as HTMLInputElement).checked;
    renderStatus();
    save(60);
  });

  triggerBtn.addEventListener("click", () => {
    if (capturing) stopCapture();
    else startCapture();
  });

  window.addEventListener(
    "mousedown",
    (e) => {
      if (!capturing) return;
      e.preventDefault();
      e.stopPropagation();
      const map = ["left", "middle", "right", "x1", "x2"];
      const code = map[e.button];
      if (code) setTrigger(code, MOUSE_NAME[code]);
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
      const code = e.keyCode || e.which;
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

  $<HTMLInputElement>("hold").addEventListener("input", (e) => {
    cfg.trigger.holdMs = Number((e.target as HTMLInputElement).value);
    $("hold-val").textContent = `${cfg.trigger.holdMs} мс`;
    renderStatus();
    save();
  });

  $<HTMLInputElement>("swallow").addEventListener("change", (e) => {
    cfg.trigger.swallow = (e.target as HTMLInputElement).checked;
    save(60);
  });

  $<HTMLInputElement>("fullscreen").addEventListener("change", (e) => {
    cfg.behavior.disableInFullscreen = (e.target as HTMLInputElement).checked;
    save(60);
  });

  $<HTMLInputElement>("autostart").addEventListener("change", (e) => {
    cfg.behavior.autostart = (e.target as HTMLInputElement).checked;
    save(60);
  });

  $<HTMLSelectElement>("lang").addEventListener("change", (e) => {
    cfg.language = (e.target as HTMLSelectElement).value as "ru" | "en";
    renderSlots();
    save(60);
  });

  $<HTMLInputElement>("radius").addEventListener("input", (e) => {
    cfg.appearance.radius = Number((e.target as HTMLInputElement).value);
    $("radius-val").textContent = String(cfg.appearance.radius);
    save();
  });

  $<HTMLInputElement>("dead").addEventListener("input", (e) => {
    cfg.appearance.deadZone = Number((e.target as HTMLInputElement).value);
    $("dead-val").textContent = String(cfg.appearance.deadZone);
    save();
  });

  $<HTMLInputElement>("iconsize").addEventListener("input", (e) => {
    cfg.appearance.iconSize = Number((e.target as HTMLInputElement).value);
    $("iconsize-val").textContent = String(cfg.appearance.iconSize);
    save();
  });

  $<HTMLInputElement>("zoom").addEventListener("input", (e) => {
    cfg.appearance.zoomMs = Number((e.target as HTMLInputElement).value);
    $("zoom-val").textContent = `${cfg.appearance.zoomMs} мс`;
    save();
  });

  $<HTMLInputElement>("pspeed").addEventListener("input", (e) => {
    cfg.appearance.pointerSpeed = Number((e.target as HTMLInputElement).value);
    $("pspeed-val").textContent = `×${cfg.appearance.pointerSpeed.toFixed(1)}`;
    save();
  });

  $<HTMLInputElement>("center-icon").addEventListener("change", (e) => {
    cfg.appearance.showCenterIcon = (e.target as HTMLInputElement).checked;
    save(60);
  });

  $<HTMLInputElement>("center-caption").addEventListener("change", (e) => {
    cfg.appearance.showCenterCaption = (e.target as HTMLInputElement).checked;
    save(60);
  });

  $<HTMLInputElement>("accent").addEventListener("input", (e) => {
    cfg.appearance.accent = (e.target as HTMLInputElement).value;
    applyAccent();
    renderSwatches();
    save(200);
  });

  $("preview").addEventListener("click", () => {
    invoke("preview_menu").catch((e) => showToast(String(e)));
  });

  $("open-config").addEventListener("click", () => {
    invoke("open_config_dir").catch((e) => showToast(String(e)));
  });

  $("reset").addEventListener("click", async () => {
    if (!window.confirm("Вернуть все настройки к значениям по умолчанию?")) return;
    try {
      cfg = await invoke<Config>("reset_config");
      renderAll();
      showToast("Сброшено");
    } catch (e) {
      showToast(String(e));
    }
  });

  $("sub-add")?.remove();
}

function renderAll() {
  applyAccent();
  renderGeneral();
  renderSlots();
  renderLook();
}

async function boot() {
  bind();
  cfg = await invoke<Config>("get_config");
  renderAll();

  const hash = (location.hash || "").replace("#", "");
  if (hash && document.getElementById(`tab-${hash}`)) {
    document.querySelectorAll(".tabs button").forEach((b) => {
      b.classList.toggle("on", (b as HTMLElement).dataset.tab === hash);
    });
    document.querySelectorAll(".panel").forEach((p) => p.classList.toggle("on", p.id === `tab-${hash}`));
    const titles: Record<string, string> = {
      general: "Общее",
      ring: "Кольцо",
      look: "Вид",
      about: "О программе",
    };
    $("page-title").textContent = titles[hash] || "Slider";
  }

  try {
    const st = await invoke<{ version: string; configPath: string; autostart: boolean }>("get_status");
    $("version").textContent = st.version;
    $("cfg-path").textContent = st.configPath;
    if (st.autostart !== cfg.behavior.autostart) {
      cfg.behavior.autostart = st.autostart;
      $<HTMLInputElement>("autostart").checked = st.autostart;
    }
  } catch {
    /* ignore */
  }
}

boot().catch((e) => showToast(String(e)));
