// The colour themes in Preferences. A theme is a short palette; every colour
// token in styles/tokens.css is worked out from it here and set on the page,
// over the stylesheets' own values.
//
// The community themes use the hex values their authors publish. A colour too
// faint to read at the app's small sizes is made darker on a light page, or
// lighter on a dark one, until it can be (`readable`), so a theme made for
// code still works on cards.

export interface Theme {
  id: string;
  name: string;
  light?: boolean;
  /** The sidebar and what floats over the page. */
  panel: string;
  page: string;
  text: string;
  good: string;
  warn: string;
  bad: string;
  blue: string;
  violet: string;
  /** Switches that are on: the theme's signature colour. */
  accent: string;
  /** Left out where a theme has no such colour; a blend stands in. */
  teal?: string;
  pink?: string;
}

/** The look in the stylesheets: choosing it sets nothing over them. */
export const DEFAULT_THEME = "obdium-dark";

export const THEMES: Theme[] = [
  { id: DEFAULT_THEME, name: "OBDium Dark", panel: "#0f0f0f", page: "#121212", text: "#f7f3ff", good: "#6fcf97", warn: "#e0b15a", bad: "#ec7b72", blue: "#5aa2e6", violet: "#a98ae6", teal: "#4fc1c0", pink: "#e68ac0", accent: "#1a69ae" },
  { id: "vscode-dark", name: "VS Code Dark", panel: "#181818", page: "#1f1f1f", text: "#cccccc", good: "#89d185", warn: "#cca700", bad: "#f85149", blue: "#4daafc", violet: "#b180d7", accent: "#0078d4" },
  { id: "one-dark", name: "One Dark Pro", panel: "#21252b", page: "#282c34", text: "#d7dae0", good: "#98c379", warn: "#e5c07b", bad: "#e06c75", blue: "#61afef", violet: "#c678dd", teal: "#56b6c2", accent: "#528bff" },
  { id: "dracula", name: "Dracula", panel: "#21222c", page: "#282a36", text: "#f8f8f2", good: "#50fa7b", warn: "#f1fa8c", bad: "#ff5555", blue: "#8be9fd", violet: "#bd93f9", pink: "#ff79c6", accent: "#bd93f9" },
  { id: "catppuccin-mocha", name: "Catppuccin Mocha", panel: "#181825", page: "#1e1e2e", text: "#cdd6f4", good: "#a6e3a1", warn: "#f9e2af", bad: "#f38ba8", blue: "#89b4fa", violet: "#cba6f7", teal: "#94e2d5", pink: "#f5c2e7", accent: "#cba6f7" },
  { id: "catppuccin-macchiato", name: "Catppuccin Macchiato", panel: "#1e2030", page: "#24273a", text: "#cad3f5", good: "#a6da95", warn: "#eed49f", bad: "#ed8796", blue: "#8aadf4", violet: "#c6a0f6", teal: "#8bd5ca", pink: "#f5bde6", accent: "#c6a0f6" },
  { id: "catppuccin-frappe", name: "Catppuccin Frappé", panel: "#292c3c", page: "#303446", text: "#c6d0f5", good: "#a6d189", warn: "#e5c890", bad: "#e78284", blue: "#8caaee", violet: "#ca9ee6", teal: "#81c8be", pink: "#f4b8e4", accent: "#ca9ee6" },
  { id: "tokyo-night", name: "Tokyo Night", panel: "#16161e", page: "#1a1b26", text: "#c0caf5", good: "#9ece6a", warn: "#e0af68", bad: "#f7768e", blue: "#7aa2f7", violet: "#bb9af7", teal: "#73daca", accent: "#7aa2f7" },
  { id: "nord", name: "Nord", panel: "#292e39", page: "#2e3440", text: "#eceff4", good: "#a3be8c", warn: "#ebcb8b", bad: "#bf616a", blue: "#81a1c1", violet: "#b48ead", teal: "#8fbcbb", accent: "#88c0d0" },
  { id: "gruvbox-dark", name: "Gruvbox Dark", panel: "#1d2021", page: "#282828", text: "#ebdbb2", good: "#b8bb26", warn: "#fabd2f", bad: "#fb4934", blue: "#83a598", violet: "#d3869b", teal: "#8ec07c", accent: "#fe8019" },
  { id: "github-dark", name: "GitHub Dark", panel: "#010409", page: "#0d1117", text: "#e6edf3", good: "#3fb950", warn: "#d29922", bad: "#ff7b72", blue: "#58a6ff", violet: "#bc8cff", teal: "#39c5cf", pink: "#f778ba", accent: "#1f6feb" },
  { id: "monokai", name: "Monokai", panel: "#1e1f1c", page: "#272822", text: "#f8f8f2", good: "#a6e22e", warn: "#e6db74", bad: "#f92672", blue: "#66d9ef", violet: "#ae81ff", accent: "#a6e22e" },
  { id: "solarized-dark", name: "Solarized Dark", panel: "#00212b", page: "#002b36", text: "#eee8d5", good: "#859900", warn: "#b58900", bad: "#dc322f", blue: "#268bd2", violet: "#6c71c4", teal: "#2aa198", pink: "#d33682", accent: "#2aa198" },
  { id: "rose-pine", name: "Rosé Pine", panel: "#16141f", page: "#191724", text: "#e0def4", good: "#95b1ac", warn: "#f6c177", bad: "#eb6f92", blue: "#3e8fb0", violet: "#c4a7e7", teal: "#9ccfd8", pink: "#ebbcba", accent: "#c4a7e7" },
  { id: "everforest", name: "Everforest", panel: "#232a2e", page: "#2d353b", text: "#d3c6aa", good: "#a7c080", warn: "#dbbc7f", bad: "#e67e80", blue: "#7fbbb3", violet: "#d699b6", teal: "#83c092", accent: "#a7c080" },
  { id: "kanagawa", name: "Kanagawa", panel: "#16161d", page: "#1f1f28", text: "#dcd7ba", good: "#98bb6c", warn: "#e6c384", bad: "#e46876", blue: "#7e9cd8", violet: "#957fb8", teal: "#7aa89f", pink: "#d27e99", accent: "#7e9cd8" },
  { id: "night-owl", name: "Night Owl", panel: "#010e1a", page: "#011627", text: "#d6deeb", good: "#22da6e", warn: "#ecc48d", bad: "#ef5350", blue: "#82aaff", violet: "#c792ea", teal: "#7fdbca", accent: "#7e57c2" },
  { id: "ayu-dark", name: "Ayu Dark", panel: "#0d1017", page: "#10141c", text: "#bfbdb6", good: "#70bf56", warn: "#fdb04c", bad: "#f07178", blue: "#4fbfff", violet: "#d2a6ff", teal: "#95e6cb", accent: "#e6b450" },

  { id: "obdium-light", name: "OBDium Light", light: true, panel: "#f5f4f7", page: "#ffffff", text: "#1d1a22", good: "#1b7f4d", warn: "#946200", bad: "#c8372d", blue: "#1a69ae", violet: "#7650c4", teal: "#0f7f7e", pink: "#b23a86", accent: "#1a69ae" },
  { id: "vscode-light", name: "VS Code Light", light: true, panel: "#f8f8f8", page: "#ffffff", text: "#3b3b3b", good: "#388a34", warn: "#895503", bad: "#e51400", blue: "#005fb8", violet: "#652d90", accent: "#005fb8" },
  { id: "one-light", name: "One Light", light: true, panel: "#eaeaeb", page: "#fafafa", text: "#383a42", good: "#50a14f", warn: "#c18401", bad: "#e45649", blue: "#4078f2", violet: "#a626a4", teal: "#0184bc", accent: "#526fff" },
  { id: "catppuccin-latte", name: "Catppuccin Latte", light: true, panel: "#e6e9ef", page: "#eff1f5", text: "#4c4f69", good: "#40a02b", warn: "#df8e1d", bad: "#d20f39", blue: "#1e66f5", violet: "#8839ef", teal: "#179299", pink: "#ea76cb", accent: "#8839ef" },
  { id: "github-light", name: "GitHub Light", light: true, panel: "#f6f8fa", page: "#ffffff", text: "#1f2328", good: "#1a7f37", warn: "#9a6700", bad: "#cf222e", blue: "#0969da", violet: "#8250df", teal: "#1b7c83", pink: "#bf3989", accent: "#0969da" },
  { id: "solarized-light", name: "Solarized Light", light: true, panel: "#eee8d5", page: "#fdf6e3", text: "#073642", good: "#859900", warn: "#b58900", bad: "#dc322f", blue: "#268bd2", violet: "#6c71c4", teal: "#2aa198", pink: "#d33682", accent: "#268bd2" },
  { id: "gruvbox-light", name: "Gruvbox Light", light: true, panel: "#f2e5bc", page: "#fbf1c7", text: "#3c3836", good: "#79740e", warn: "#b57614", bad: "#9d0006", blue: "#076678", violet: "#8f3f71", teal: "#427b58", accent: "#af3a03" },
  { id: "rose-pine-dawn", name: "Rosé Pine Dawn", light: true, panel: "#f2e9e1", page: "#faf4ed", text: "#575279", good: "#6d8f89", warn: "#ea9d34", bad: "#b4637a", blue: "#286983", violet: "#907aa9", teal: "#56949f", pink: "#d7827e", accent: "#907aa9" },
  { id: "ayu-light", name: "Ayu Light", light: true, panel: "#f3f4f5", page: "#fcfcfc", text: "#5c6166", good: "#6cbf43", warn: "#e7a100", bad: "#f07171", blue: "#21a1e2", violet: "#a37acc", teal: "#4cbf99", accent: "#f29718" },
];

export const findTheme = (id: string | undefined) => THEMES.find((theme) => theme.id === id) ?? THEMES[0];

const channels = (hex: string) => [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16));

/** `from` moved towards `to`: 0 is all `from`, 1 is all `to`. */
export function mix(from: string, to: string, amount: number): string {
  const end = channels(to);
  const parts = channels(from).map((value, i) => Math.round(value + (end[i] - value) * amount));
  return "#" + parts.map((value) => value.toString(16).padStart(2, "0")).join("");
}

function luminance(hex: string) {
  const [r, g, b] = channels(hex).map((value) => {
    const part = value / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG's contrast ratio, 1 to 21. Small text needs 4.5. */
export function contrast(a: string, b: string): number {
  const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (high + 0.05) / (low + 0.05);
}

/** Every colour token (styles/tokens.css) as this theme has it. */
export function themeTokens(theme: Theme): Record<string, string> {
  const { panel, page, text, light = false } = theme;

  const strongest = light ? "#000000" : "#ffffff";
  const readable = (colour: string, ratio = 4.5) => {
    for (let amount = 0; amount < 1; amount += 0.04) {
      const moved = mix(colour, strongest, amount);
      if (Math.min(contrast(moved, page), contrast(moved, panel)) >= ratio) return moved;
    }
    return strongest;
  };
  // The steps between page and text are the default theme's own. Light pages
  // need bigger ones for lines to show as well.
  const step = (dark: number, onLight: number) => mix(page, text, light ? onLight : dark);

  const quiet = readable(mix(text, page, 0.28), 5.2);
  const faint = readable(mix(text, page, 0.42));
  const warn = readable(theme.warn);
  const accent = readable(theme.accent, 3);

  return {
    "--scheme": light ? "light" : "dark",

    "--panel": panel,
    "--page": page,
    "--raised": step(0.015, 0.02),
    "--raised-2": step(0.04, 0.04),
    "--hover": step(0.05, 0.055),
    "--raised-3": step(0.06, 0.065),
    "--hover-2": step(0.105, 0.1),
    "--pressed": step(0.11, 0.13),
    "--scroll-thumb": step(0.12, 0.18),

    "--line-soft": step(0.065, 0.09),
    "--line-faint": step(0.08, 0.1),
    "--line": step(0.09, 0.12),
    "--line-2": step(0.15, 0.2),
    "--line-hover": step(0.22, 0.32),
    "--line-focus": step(0.26, 0.42),
    "--rule": step(0.24, 0.32),

    "--text": text,
    "--text-body": mix(text, quiet, 0.1),
    "--marker": text,
    "--marker-hover": mix(text, strongest, 0.4),
    "--on-marker": page,
    "--text-cool": mix(text, quiet, 0.3),
    "--text-soft": mix(text, quiet, 0.5),
    "--quiet": quiet,
    "--muted": mix(quiet, faint, 0.4),
    "--dim": mix(quiet, faint, 0.7),
    "--faint": faint,
    "--fainter": step(0.24, 0.36),

    "--good": readable(theme.good),
    "--warn": warn,
    "--bad": readable(theme.bad),
    "--blue": readable(theme.blue),
    "--graph": readable(theme.blue),
    "--note": mix(warn, quiet, 0.5),
    "--violet": readable(theme.violet),
    "--teal": readable(theme.teal ?? mix(theme.blue, theme.good, 0.5)),
    "--pink": readable(theme.pink ?? mix(theme.violet, theme.bad, 0.5)),

    "--accent": accent,
    "--on-accent": contrast(page, accent) > contrast(text, accent) ? page : text,

    "--ink": channels(text).join(" "),
    "--selection": `rgb(${channels(theme.blue).join(" ")} / 0.35)`,
    "--shadow": light ? "rgb(0 0 0 / 0.16)" : "rgb(0 0 0 / 0.5)",
    "--backdrop": light ? "rgb(0 0 0 / 0.3)" : "rgb(0 0 0 / 0.5)",
  };
}

export function applyTheme(id: string) {
  const theme = findTheme(id);
  const { style } = document.documentElement;
  for (const [token, value] of Object.entries(themeTokens(theme))) {
    if (theme.id === DEFAULT_THEME) style.removeProperty(token);
    else style.setProperty(token, value);
  }
}

/** A token's colour now, for what is drawn on a canvas and can't use var(). */
export const tokenColour = (token: string) => getComputedStyle(document.documentElement).getPropertyValue(token).trim();
