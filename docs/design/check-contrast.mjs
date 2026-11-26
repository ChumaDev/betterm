// Checks WCAG 2.x contrast for the Betterm colour tokens.
// Usage: node docs/design/check-contrast.mjs
// Reads tokens.json from the same directory. Exits with code 1 if any pair fails.
//
// Thresholds:
//   text on background ............ 4.5:1 (WCAG 1.4.3, AA normal text)
//   non-text UI boundaries, focus . 3:1   (WCAG 1.4.11)

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const tokens = JSON.parse(readFileSync(join(here, "tokens.json"), "utf8"));

function hexToRgb(hex) {
  const h = hex.replace("#", "");
  if (h.length !== 6 && h.length !== 8) throw new Error(`Not an opaque or RGBA hex colour: ${hex}`);
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16));
}

function luminance(hex) {
  const [r, g, b] = hexToRgb(hex).map((c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function ratio(a, b) {
  const la = luminance(a);
  const lb = luminance(b);
  const [hi, lo] = la >= lb ? [la, lb] : [lb, la];
  return (hi + 0.05) / (lo + 0.05);
}

const TEXT = 4.5;
const NON_TEXT = 3.0;
let failures = 0;
let worstText = null;
let worstNonText = null;

function check(theme, kind, label, fg, bg, min) {
  const r = ratio(fg, bg);
  const pass = r >= min;
  if (!pass) failures += 1;
  const entry = { theme, kind, label, fg, bg, ratio: r, min, pass };
  if (kind === "text") {
    if (!worstText || r < worstText.ratio) worstText = entry;
  } else if (!worstNonText || r < worstNonText.ratio) {
    worstNonText = entry;
  }
  return entry;
}

for (const [theme, t] of Object.entries(tokens.themes)) {
  const c = t.color;
  const layers = {
    "bg.0": c.bg["0"],
    "bg.1": c.bg["1"],
    "bg.2": c.bg["2"],
    "bg.3": c.bg["3"],
    "surface.default": c.surface.default,
    "surface.raised": c.surface.raised,
  };
  const results = [];

  // Text tokens on every background layer.
  for (const [name, hex] of Object.entries({
    "text.primary": c.text.primary,
    "text.secondary": c.text.secondary,
    "text.muted": c.text.muted,
    "accent.default": c.accent.default,
    "success.default": c.success.default,
    "warning.default": c.warning.default,
    "danger.default": c.danger.default,
    "info.default": c.info.default,
  })) {
    for (const [layer, bg] of Object.entries(layers)) {
      results.push(check(theme, "text", `${name} on ${layer}`, hex, bg, TEXT));
    }
  }

  // Text on tinted state backgrounds (selected rows, status badges).
  for (const tint of ["accent", "success", "warning", "danger", "info"]) {
    const bg = c[tint].subtle;
    results.push(check(theme, "text", `text.primary on ${tint}.subtle`, c.text.primary, bg, TEXT));
  }
  for (const status of ["success", "warning", "danger", "info"]) {
    results.push(check(theme, "text", `${status}.default on ${status}.subtle`, c[status].default, c[status].subtle, TEXT));
  }
  results.push(check(theme, "text", "text.primary on accent.subtle (selected row)", c.text.primary, c.accent.subtle, TEXT));

  // Text on filled accent (buttons).
  results.push(check(theme, "text", "accent.on on accent.default (button label)", c.accent.on, c.accent.default, TEXT));
  results.push(check(theme, "text", "accent.on on accent.hover (button hover)", c.accent.on, c.accent.hover, TEXT));

  // Non-text: focus ring, control outline, accent indicators on every layer.
  for (const [layer, bg] of Object.entries(layers)) {
    results.push(check(theme, "nontext", `focus on ${layer}`, c.focus, bg, NON_TEXT));
    results.push(check(theme, "nontext", `border.strong on ${layer}`, c.border.strong, bg, NON_TEXT));
    results.push(check(theme, "nontext", `accent.default on ${layer}`, c.accent.default, bg, NON_TEXT));
  }

  // Terminal palette. Every ANSI slot is held to 4.5:1 against the terminal background.
  const tb = c.terminal.background;
  results.push(check(theme, "text", "terminal.foreground on terminal.background", c.terminal.foreground, tb, TEXT));
  results.push(check(theme, "text", "terminal.foreground on terminal.selection", c.terminal.foreground, c.terminal.selection, TEXT));
  for (const [slot, hex] of Object.entries(c.terminal.ansi)) {
    results.push(check(theme, "text", `ansi.${slot} on terminal.background`, hex, tb, TEXT));
  }
  results.push(check(theme, "nontext", "terminal.cursor on terminal.background", c.terminal.cursor, tb, NON_TEXT));

  const fails = results.filter((r) => !r.pass);
  const minText = results.filter((r) => r.kind === "text").reduce((a, b) => (b.ratio < a.ratio ? b : a));
  console.log(`\n[${theme}] ${results.length} pairs checked, ${fails.length} failing`);
  console.log(`  lowest text pair: ${minText.label} = ${minText.ratio.toFixed(2)}:1 (min ${minText.min}:1)`);
  for (const f of fails) {
    console.log(`  FAIL ${f.label}: ${f.ratio.toFixed(2)}:1 < ${f.min}:1 (${f.fg} on ${f.bg})`);
  }
}

console.log("\nWorst text pair (4.5:1 threshold):");
console.log(`  [${worstText.theme}] ${worstText.label}: ${worstText.ratio.toFixed(2)}:1 (${worstText.fg} on ${worstText.bg})`);
console.log("Worst non-text pair (3:1 threshold):");
console.log(`  [${worstNonText.theme}] ${worstNonText.label}: ${worstNonText.ratio.toFixed(2)}:1 (${worstNonText.fg} on ${worstNonText.bg})`);

if (failures > 0) {
  console.log(`\n${failures} pair(s) below threshold.`);
  process.exit(1);
}
console.log("\nAll pairs meet their thresholds.");
