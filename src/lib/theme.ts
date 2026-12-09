export type ThemeId =
  | "stillwater-dark"
  | "stillwater-light"
  | "midnight-ember"
  | "frosted-zenith";

export interface ThemeOption {
  id: ThemeId;
  name: string;
  tagline: string;
  mode: "dark" | "light";
  accent: string;
  surface: string;
  container: string;
}

export const THEMES: ThemeOption[] = [
  {
    id: "stillwater-dark",
    name: "子夜青",
    tagline: "冷静 · 克制",
    mode: "dark",
    accent: "#6FD8CF",
    surface: "#0D1412",
    container: "#151D1A",
  },
  {
    id: "stillwater-light",
    name: "清晨青",
    tagline: "明亮 · 通透",
    mode: "light",
    accent: "#006A63",
    surface: "#F4FBF8",
    container: "#EEF5F2",
  },
  {
    id: "midnight-ember",
    name: "极夜星火",
    tagline: "科技 · 一簇火",
    mode: "dark",
    accent: "#FF5722",
    surface: "#0A0A0C",
    container: "#17171B",
  },
  {
    id: "frosted-zenith",
    name: "长昼蓝",
    tagline: "开阔 · 冷光",
    mode: "light",
    accent: "#5B8DEF",
    surface: "#F8FAFD",
    container: "#ECF1F8",
  },
];

export function normalizeTheme(value: string | null | undefined): ThemeId {
  if (value === "light") return "stillwater-light";
  if (value === "dark") return "stillwater-dark";
  const found = THEMES.find((theme) => theme.id === value);
  return found ? found.id : "stillwater-dark";
}

export function themeById(id: ThemeId): ThemeOption {
  return THEMES.find((theme) => theme.id === id) ?? THEMES[0];
}

export function readStoredTheme(): ThemeId {
  if (typeof localStorage === "undefined") return "stillwater-dark";
  return normalizeTheme(localStorage.getItem("sdm-theme"));
}

export function applyTheme(id: ThemeId) {
  if (typeof document === "undefined") return;
  document.documentElement.dataset.theme = id;
  localStorage.setItem("sdm-theme", id);
}

export function nextTheme(id: ThemeId): ThemeId {
  const index = THEMES.findIndex((theme) => theme.id === id);
  return THEMES[(index + 1) % THEMES.length].id;
}
