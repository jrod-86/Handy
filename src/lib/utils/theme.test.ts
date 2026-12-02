import { describe, expect, test } from "bun:test";
import { ACCENT_PRESETS, buttonShade, isHexColor } from "./theme";

const luminance = (hex: string) => {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const s = parseInt(hex.slice(i, i + 2), 16) / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

describe("accent presets", () => {
  test("there are 20 distinct presets including the original pink", () => {
    expect(ACCENT_PRESETS.length).toBe(20);
    expect(ACCENT_PRESETS[0]).toEqual({ id: "pink", color: null });
    const colors = ACCENT_PRESETS.map((p) => p.color);
    expect(new Set(colors).size).toBe(colors.length);
    colors.filter(Boolean).forEach((c) => expect(isHexColor(c)).toBe(true));
  });

  test("button shades keep white text readable for every preset", () => {
    for (const { color } of ACCENT_PRESETS) {
      if (!color) continue;
      const shade = buttonShade(color);
      const contrast = 1.05 / (luminance(shade) + 0.05);
      expect(contrast).toBeGreaterThanOrEqual(4.5);
    }
  });
});
