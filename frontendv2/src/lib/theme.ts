import { createSignal } from "solid-js";
import { setSetting } from "~/lib/api/api";
import type { ThemePreference } from "~/lib/types";

/**
 * One theme setting. The Tera dashboard had two that ignored each other: the
 * navbar toggle (localStorage, changes the page) and a Settings switch (saved
 * on the account, changed nothing on screen). Both now drive this store:
 * applied immediately, remembered per browser, and saved to the account.
 */
export type Theme = "light" | "dark";

const STORAGE_KEY = "theme";

function readStored(): Theme | null {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    return value === "light" || value === "dark" ? value : null;
  } catch {
    return null;
  }
}

function apply(theme: Theme) {
  document.documentElement.setAttribute("data-theme", theme);
  try {
    localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    /* not persisted in this browser */
  }
}

const [theme, setThemeSignal] = createSignal<Theme>(readStored() ?? "dark");

export { theme };

/** Change the theme everywhere. Saving to the account is best-effort. */
export async function setTheme(next: Theme): Promise<void> {
  setThemeSignal(next);
  apply(next);
  try {
    await setSetting("dark-mode", next === "dark");
  } catch (err) {
    console.warn("Could not save the theme preference", err);
  }
}

/**
 * On a browser that has no stored choice yet, adopt the account's preference
 * (so it follows the user to a new device). A local choice wins otherwise.
 */
export function adoptAccountTheme(preference: ThemePreference) {
  if (readStored() || preference === "system") return;
  setThemeSignal(preference);
  apply(preference);
}
