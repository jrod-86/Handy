import { commands, type Theme } from "@/bindings";

/**
 * Appearance theme handling.
 *
 * Handy already ships a full light palette and a full dark palette (see
 * `App.css`). This module lets the user pick which one is used instead of
 * always following the OS:
 *  - `system` removes the override so the `prefers-color-scheme` media query
 *    governs (the historical behaviour).
 *  - `light` / `dark` set `data-theme` on the document root, whose
 *    higher-specificity CSS selectors win over the media query.
 *
 * The choice is persisted in `AppSettings` (source of truth) and mirrored to
 * localStorage so it can be applied synchronously on boot, before React mounts,
 * avoiding a flash of the wrong palette.
 */

export const THEME_STORAGE_KEY = "handy.theme";

export const THEME_OPTIONS: Theme[] = ["system", "light", "dark"];

const isTheme = (value: unknown): value is Theme =>
  value === "system" || value === "light" || value === "dark";

/** Apply a theme to the document root and remember it for the next launch. */
export const applyTheme = (theme: Theme): void => {
  const root = document.documentElement;
  if (theme === "system") {
    delete root.dataset.theme;
  } else {
    root.dataset.theme = theme;
  }
  try {
    localStorage.setItem(THEME_STORAGE_KEY, theme);
  } catch {
    // localStorage may be unavailable (e.g. private mode); the setting still
    // persists in AppSettings, so this only costs a one-frame flash on boot.
  }
};

/** Read the last-applied theme for synchronous boot-time application. */
export const getStoredTheme = (): Theme => {
  try {
    const stored = localStorage.getItem(THEME_STORAGE_KEY);
    if (isTheme(stored)) return stored;
  } catch {
    // ignore
  }
  return "system";
};

/* Fork: accent colour ----------------------------------------------- */

export const ACCENT_STORAGE_KEY = "handy.accent";

/** Preset accents; `null` is Handy's original pink. */
export const ACCENT_PRESETS: { id: string; color: string | null }[] = [
  { id: "pink", color: null },
  { id: "rose", color: "#fb7185" },
  { id: "red", color: "#f87171" },
  { id: "orange", color: "#fb923c" },
  { id: "amber", color: "#fbbf24" },
  { id: "yellow", color: "#facc15" },
  { id: "lime", color: "#a3e635" },
  { id: "green", color: "#4ade80" },
  { id: "emerald", color: "#34d399" },
  { id: "teal", color: "#2dd4bf" },
  { id: "cyan", color: "#22d3ee" },
  { id: "sky", color: "#38bdf8" },
  { id: "blue", color: "#60a5fa" },
  { id: "indigo", color: "#818cf8" },
  { id: "violet", color: "#a78bfa" },
  { id: "purple", color: "#c084fc" },
  { id: "fuchsia", color: "#e879f9" },
  { id: "gold", color: "#d4af37" },
  { id: "brown", color: "#c08457" },
  { id: "slate", color: "#94a3b8" },
];

/** The original pink, for showing the default swatch. */
export const DEFAULT_ACCENT = "#faa2ca";

const ACCENT_VARS = [
  "--light-color-logo-primary",
  "--dark-color-logo-primary",
  "--color-background-ui",
];

export const isHexColor = (value: unknown): value is string =>
  typeof value === "string" && /^#[0-9a-fA-F]{6}$/.test(value);

const toRgb = (hex: string): [number, number, number] => [
  parseInt(hex.slice(1, 3), 16),
  parseInt(hex.slice(3, 5), 16),
  parseInt(hex.slice(5, 7), 16),
];

const toHex = (rgb: number[]): string =>
  "#" + rgb.map((c) => Math.round(c).toString(16).padStart(2, "0")).join("");

/** WCAG relative luminance. */
const luminance = (rgb: number[]): number => {
  const [r, g, b] = rgb.map((c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

/**
 * The accent darkened just enough for white button text to stay readable
 * (WCAG contrast 4.5:1), so bright picks like yellow or lime still work.
 */
export const buttonShade = (hex: string): string => {
  const rgb = toRgb(hex);
  for (let keep = 0.85; keep > 0.1; keep -= 0.05) {
    const shade = rgb.map((c) => c * keep);
    if (1.05 / (luminance(shade) + 0.05) >= 4.5) return toHex(shade);
  }
  return toHex(rgb.map((c) => c * 0.1));
};

/** Recolour the brand accent everywhere it is used, or restore the pink. */
export const applyAccent = (color: string | null | undefined): void => {
  const root = document.documentElement;
  if (!isHexColor(color)) {
    ACCENT_VARS.forEach((v) => root.style.removeProperty(v));
  } else {
    root.style.setProperty("--light-color-logo-primary", color);
    root.style.setProperty("--dark-color-logo-primary", color);
    // Buttons and other primary actions use a deeper, readable shade.
    root.style.setProperty("--color-background-ui", buttonShade(color));
  }
  try {
    if (isHexColor(color)) localStorage.setItem(ACCENT_STORAGE_KEY, color);
    else localStorage.removeItem(ACCENT_STORAGE_KEY);
  } catch {
    // ignore; the setting still persists in AppSettings
  }
};

export const getStoredAccent = (): string | null => {
  try {
    const stored = localStorage.getItem(ACCENT_STORAGE_KEY);
    if (isHexColor(stored)) return stored;
  } catch {
    // ignore
  }
  return null;
};

/** Apply the persisted theme from AppSettings (the source of truth). */
export const syncThemeFromSettings = async (): Promise<void> => {
  try {
    const result = await commands.getAppSettings();
    if (result.status === "ok") {
      applyTheme(result.data.theme ?? "system");
      applyAccent(result.data.accent_color ?? null);
    }
  } catch (e) {
    console.warn("Failed to sync theme from settings:", e);
  }
};
