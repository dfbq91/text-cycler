import { invoke } from "@tauri-apps/api/core";

export type TransformId =
  | "no_spaces"
  | "camel_case"
  | "title_case"
  | "snake_case"
  | "kebab_case"
  | "pascal_case"
  | "upper_snake";

export interface TransformItemConfig {
  id: TransformId;
  enabled: boolean;
}

export interface AppConfig {
  enabled: boolean;
  shortcut: string;
  transforms: TransformItemConfig[];
  normalize_special_chars: boolean;
  autostart: boolean;
  restore_clipboard: boolean;
}

export interface PlatformInfo {
  os: string;
  default_shortcut: string;
  accessibility_trusted: boolean;
}

export interface TransformMeta {
  id: TransformId;
  label: string;
  isCodeStyle: boolean;
}

export const TRANSFORM_META: Record<TransformId, TransformMeta> = {
  no_spaces: { id: "no_spaces", label: "Sin espacios", isCodeStyle: false },
  camel_case: { id: "camel_case", label: "camelCase", isCodeStyle: true },
  title_case: {
    id: "title_case",
    label: "Capitalizar palabras",
    isCodeStyle: false,
  },
  snake_case: { id: "snake_case", label: "snake_case", isCodeStyle: true },
  kebab_case: { id: "kebab_case", label: "kebab-case", isCodeStyle: true },
  pascal_case: { id: "pascal_case", label: "PascalCase", isCodeStyle: true },
  upper_snake: {
    id: "upper_snake",
    label: "CONSTANT_CASE",
    isCodeStyle: true,
  },
};

export const PREVIEW_SAMPLE = "año nuevo";

export const DEFAULT_CONFIG: AppConfig = {
  enabled: true,
  shortcut: "Super+Alt+Shift+T",
  transforms: [
    { id: "no_spaces", enabled: true },
    { id: "camel_case", enabled: true },
    { id: "title_case", enabled: true },
    { id: "snake_case", enabled: false },
    { id: "kebab_case", enabled: false },
    { id: "pascal_case", enabled: false },
    { id: "upper_snake", enabled: false },
  ],
  normalize_special_chars: true,
  autostart: false,
  restore_clipboard: true,
};

export function isTauriEnv(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/**
 * Formats a Tauri shortcut string (e.g. "Super+Alt+Shift+T") into human-friendly
 * OS-specific key tokens for display badges.
 */
export function formatShortcutTokens(shortcut: string, os: string): string[] {
  const isMac = os === "macos";
  return shortcut
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => {
      const upper = part.toUpperCase();
      if (upper === "SUPER" || upper === "META" || upper === "COMMAND" || upper === "CMD") {
        return isMac ? "⌘ Cmd" : "Win";
      }
      if (upper === "ALT" || upper === "OPTION") {
        return isMac ? "⌥ Option" : "Alt";
      }
      if (upper === "SHIFT") {
        return isMac ? "⇧ Shift" : "Shift";
      }
      if (upper === "CTRL" || upper === "CONTROL") {
        return isMac ? "⌃ Ctrl" : "Ctrl";
      }
      if (upper.startsWith("KEY") && part.length === 4) {
        return part.slice(3).toUpperCase();
      }
      if (upper.startsWith("DIGIT") && part.length === 6) {
        return part.slice(5);
      }
      return part.length === 1 ? part.toUpperCase() : part;
    });
}

/**
 * Lightweight JS mirror of the Rust preview logic for instant render before IPC returns
 * or when previewing the UI in a standard browser.
 */
export function computeLocalPreviews(
  sample: string,
  normalize: boolean
): Record<TransformId, string> {
  const clean = (s: string) =>
    normalize
      ? s
          .normalize("NFD")
          .replace(/[\u0300-\u036f]/g, "")
          .replace(/[^\p{L}\p{N}]/gu, "")
      : s.normalize("NFC");

  const tokens = sample
    .split(/[\s\-_./]+/)
    .filter(Boolean)
    .map(clean)
    .filter(Boolean);

  const cap = (w: string) =>
    w.length === 0 ? "" : w[0].toUpperCase() + w.slice(1).toLowerCase();

  return {
    no_spaces: normalize ? tokens.join("").toLowerCase() : tokens.join(""),
    camel_case: tokens
      .map((t, i) => (i === 0 ? t.toLowerCase() : cap(t)))
      .join(""),
    title_case: tokens.map(cap).join(" "),
    snake_case: tokens.map((t) => t.toLowerCase()).join("_"),
    kebab_case: tokens.map((t) => t.toLowerCase()).join("-"),
    pascal_case: tokens.map(cap).join(""),
    upper_snake: tokens.map((t) => t.toUpperCase()).join("_"),
  };
}

export async function getConfig(): Promise<AppConfig> {
  if (!isTauriEnv()) return DEFAULT_CONFIG;
  return invoke<AppConfig>("get_config");
}

export async function saveConfig(config: AppConfig): Promise<AppConfig> {
  if (!isTauriEnv()) return config;
  return invoke<AppConfig>("save_config", { config });
}

export async function updateShortcut(shortcut: string): Promise<AppConfig> {
  if (!isTauriEnv()) return { ...DEFAULT_CONFIG, shortcut };
  return invoke<AppConfig>("update_shortcut", { shortcut });
}

export async function resetDefaultShortcut(): Promise<AppConfig> {
  if (!isTauriEnv()) return DEFAULT_CONFIG;
  return invoke<AppConfig>("reset_default_shortcut");
}

export async function suspendShortcut(): Promise<void> {
  if (!isTauriEnv()) return;
  await invoke("suspend_shortcut");
}

export async function resumeShortcut(): Promise<void> {
  if (!isTauriEnv()) return;
  await invoke("resume_shortcut");
}

export async function getPlatformInfo(): Promise<PlatformInfo> {
  if (!isTauriEnv()) {
    const isMac =
      typeof navigator !== "undefined" &&
      navigator.platform.toLowerCase().includes("mac");
    return {
      os: isMac ? "macos" : "windows",
      default_shortcut: isMac ? "Super+Alt+Shift+T" : "Ctrl+Alt+Shift+T",
      accessibility_trusted: true,
    };
  }
  return invoke<PlatformInfo>("get_platform_info");
}

export async function openAccessibilitySettings(): Promise<void> {
  if (!isTauriEnv()) return;
  await invoke("open_accessibility_settings");
}

export async function previewTransforms(
  sample: string,
  normalizeSpecialChars: boolean
): Promise<Record<TransformId, string>> {
  if (!isTauriEnv()) {
    return computeLocalPreviews(sample, normalizeSpecialChars);
  }
  return invoke<Record<TransformId, string>>("preview_transforms", {
    sample,
    normalizeSpecialChars,
  });
}
