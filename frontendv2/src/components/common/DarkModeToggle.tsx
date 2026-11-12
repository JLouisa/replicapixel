import { Icon } from "~/components/icons/Icon";
import { setTheme, theme } from "~/lib/theme";

/** Sun/moon swap in the navbar (partials/parts/dark_mode_toggle.html). Uses the shared theme store. */
export function DarkModeToggle() {
  return (
    <label class="swap swap-rotate" aria-label="Toggle dark mode">
      <input
        type="checkbox"
        checked={theme() === "light"}
        onChange={() => void setTheme(theme() === "light" ? "dark" : "light")}
      />
      <Icon name="sun" />
      <Icon name="moon" />
    </label>
  );
}
