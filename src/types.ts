export type Kind = "app" | "file" | "folder" | "url";

export interface Slot {
  id: string;
  label: string;
  kind: Kind;
  target: string;
  /** Custom image shown instead of the target icon. */
  icon?: string;
  args?: string;
  workdir?: string;
}

export interface Config {
  version: number;
  enabled: boolean;
  language: "ru" | "en";
  trigger: {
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
    ringScale: number;
    zoomMs: number;
    pointerSpeed: number;
    showCenterIcon: boolean;
    showCenterCaption: boolean;
  };
  ring: { slots: Slot[] };
}

export function slotTitle(slot: Slot): string {
  return slot.label || slot.target || "—";
}
