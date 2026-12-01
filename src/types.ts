export type Kind = "app" | "file" | "folder" | "url";

export interface Slot {
  id: string;
  label: string;
  labelEn?: string;
  kind: Kind;
  target: string;
  args?: string;
  workdir?: string;
}

export interface Config {
  version: number;
  enabled: boolean;
  language: "ru" | "en";
  trigger: {
    device?: "mouse" | "key";
    code: string;
    label?: string;
    holdMs: number;
    swallow: boolean;
  };
  behavior: {
    disableInFullscreen: boolean;
    autostart: boolean;
  };
  appearance: {
    radius: number;
    deadZone: number;
    accent: string;
    iconSize: number;
    zoomMs: number;
    pointerSpeed: number;
    showCenterIcon: boolean;
    showCenterCaption: boolean;
  };
  ring: { slots: Slot[] };
}

export const KIND_LABEL: Record<Kind, { ru: string; en: string }> = {
  app: { ru: "Приложение", en: "Application" },
  file: { ru: "Файл", en: "File" },
  folder: { ru: "Папка", en: "Folder" },
  url: { ru: "Ссылка", en: "Link" },
};

export function slotTitle(slot: Slot, lang: "ru" | "en"): string {
  const t = lang === "en" ? slot.labelEn || slot.label : slot.label || slot.labelEn || "";
  return t || slot.target || "—";
}
