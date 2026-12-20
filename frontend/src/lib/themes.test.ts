import { describe, expect, it } from "vitest";
import { contrast, DEFAULT_THEME, findTheme, THEMES, themeTokens } from "./themes";
import css from "../styles/tokens.css?raw";

const tokens = [...css.matchAll(/^\s*(--[\w-]+):/gm)].map((match) => match[1]);

describe("themes", () => {
  it("have their own ids and names", () => {
    expect(new Set(THEMES.map((theme) => theme.id)).size).toBe(THEMES.length);
    expect(new Set(THEMES.map((theme) => theme.name)).size).toBe(THEMES.length);
  });

  it("falls back to the default for a theme it doesn't know", () => {
    expect(findTheme("gone").id).toBe(DEFAULT_THEME);
    expect(findTheme(undefined).id).toBe(DEFAULT_THEME);
  });

  // A token missing here would keep the default theme's dark value.
  it("set every colour token, and only those", () => {
    for (const theme of THEMES) expect(Object.keys(themeTokens(theme)).sort()).toEqual([...tokens].sort());
  });

  it.each(THEMES)("$name can be read", (theme) => {
    const set = themeTokens(theme);
    for (const surface of ["--page", "--panel"]) {
      for (const colour of ["--text", "--quiet", "--dim", "--faint", "--good", "--warn", "--bad", "--blue", "--violet", "--teal", "--pink"]) {
        expect(contrast(set[colour], set[surface]), `${colour} on ${surface}`).toBeGreaterThanOrEqual(4.4);
      }
    }
    expect(contrast(set["--on-marker"], set["--marker"])).toBeGreaterThanOrEqual(4.5);
    expect(contrast(set["--on-accent"], set["--accent"])).toBeGreaterThanOrEqual(3);
  });
});
