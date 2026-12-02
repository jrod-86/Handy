// Run with: bun src/lib/utils/theme.test.ts
import assert from "node:assert/strict";
import { ACCENT_PRESETS, buttonShade, isHexColor } from "./theme";

const luminance = (hex: string) => {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const s = parseInt(hex.slice(i, i + 2), 16) / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

// 20 distinct presets, the original pink first.
assert.equal(ACCENT_PRESETS.length, 20);
assert.deepEqual(ACCENT_PRESETS[0], { id: "pink", color: null });
const colors = ACCENT_PRESETS.map((p) => p.color);
assert.equal(new Set(colors).size, colors.length);
for (const c of colors) if (c !== null) assert.ok(isHexColor(c), c);

// White button text stays readable (WCAG 4.5:1) on every preset's shade.
for (const { id, color } of ACCENT_PRESETS) {
  if (!color) continue;
  const contrast = 1.05 / (luminance(buttonShade(color)) + 0.05);
  assert.ok(contrast >= 4.5, `${id}: contrast ${contrast.toFixed(2)}`);
}

console.log("theme tests passed");
