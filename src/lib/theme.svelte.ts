import { appSetTheme, appTheme, type Theme } from "./ipc";

export const appearance = $state<{ theme: Theme }>({ theme: "system" });

/**
 * Shows `theme` on this page: `light-dark()` follows the root's `color-scheme`, not the window's
 * own theme. Post-its and the preview apply it from their updates.
 */
export function applyColorScheme(theme: Theme) {
  document.documentElement.style.colorScheme = theme === "system" ? "light dark" : theme;
}

function apply(theme: Theme) {
  appearance.theme = theme;
  applyColorScheme(theme);
}

export async function loadTheme() {
  apply(await appTheme().catch(() => "system" as const));
}

export async function chooseTheme(theme: Theme) {
  await appSetTheme(theme);
  apply(theme);
}
