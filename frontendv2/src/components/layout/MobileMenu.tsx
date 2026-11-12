import { A, useLocation } from "@solidjs/router";
import { createEffect, createSignal, For, on, onCleanup, onMount } from "solid-js";
import { Icon } from "~/components/icons/Icon";
import { useI18n } from "~/lib/i18n";
import { logout } from "~/lib/api/api";
import { NAV_ITEMS } from "./nav";

/**
 * Burger button + slide-in drawer (navbar_mobile.html / navbar_mobile_dashboard.html).
 * Replaces setupMobileMenu() in lib.js and interactions.js.
 */
export function MobileMenu() {
  const { t } = useI18n();
  const [open, setOpen] = createSignal(false);
  const location = useLocation();

  // Close after navigating (the old items had a "close-menu-buttons" class for this).
  createEffect(on(() => location.pathname, () => setOpen(false), { defer: true }));

  createEffect(() => {
    document.body.style.overflow = open() ? "hidden" : "";
  });

  onMount(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("keydown", onKey);
    onCleanup(() => {
      document.removeEventListener("keydown", onKey);
      document.body.style.overflow = "";
    });
  });

  const itemClass =
    "h-16 w-full mx-auto flex items-center justify-center gap-2 hover:bg-base-300 cursor-pointer text-base-content";

  return (
    <div class="md:hidden flex items-center gap-2">
      <button type="button" aria-label={t("studio-open-menu")} class="cursor-pointer" onClick={() => setOpen(true)}>
        <Icon name="mobileMenu" />
      </button>

      <div
        class="fixed inset-0 z-[18] transition-opacity duration-300"
        style={{
          "background-color": "rgba(0, 0, 0, 0.5)",
          opacity: open() ? 1 : 0,
          "pointer-events": open() ? "auto" : "none",
        }}
        onClick={() => setOpen(false)}
      />

      <nav
        class="px-5 z-[22] bg-base-300 w-40 h-full border border-base-300 overflow-y-auto fixed top-0 right-0 transition-transform duration-300"
        style={{ transform: open() ? "translateX(0)" : "translateX(100%)" }}
        aria-hidden={!open()}
      >
        <button type="button" class={itemClass} aria-label={t("studio-close-menu")} onClick={() => setOpen(false)}>
          <Icon name="x" />
        </button>
        <ul>
          <For each={NAV_ITEMS}>
            {(item) => (
              <li>
                <A href={item.href} class={itemClass} activeClass="bg-base-100">
                  <Icon name={item.icon} /> {t(item.label)}
                </A>
              </li>
            )}
          </For>
          <li>
            <button type="button" onClick={() => void logout()} class={`${itemClass} hover:bg-red-200`}>
              <Icon name="logout" /> {t("sidebar-tooltip-logout")}
            </button>
          </li>
        </ul>
      </nav>
    </div>
  );
}
