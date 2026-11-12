import { A } from "@solidjs/router";
import { For } from "solid-js";
import { Icon } from "~/components/icons/Icon";
import { useI18n } from "~/lib/i18n";
import { logout } from "~/lib/api/api";
import { NAV_ITEMS } from "./nav";

/**
 * Desktop sidebar (dashboard_sidebar.html). The router's <A> replaces
 * hx-get/hx-push-url, its active class replaces the Alpine `active` variable,
 * and it preloads route data on hover like the htmx `preload="mouseover"` did.
 */
export function Sidebar() {
  const { t } = useI18n();

  return (
    <aside class="hidden sm:flex flex-col items-center text-gray-700 shadow h-full mt-8">
      <ul class="flex flex-col">
        <For each={NAV_ITEMS}>
          {(item) => (
            <li class="text-base-content tooltip tooltip-right" data-tip={t(item.label)}>
              <A
                href={item.href}
                class="h-16 px-6 flex justify-center items-center w-full cursor-pointer"
                activeClass="bg-base-300"
                inactiveClass="hover:bg-base-300"
                aria-label={t(item.label)}
              >
                <Icon name={item.icon} />
              </A>
            </li>
          )}
        </For>
      </ul>

      <div class="mt-auto h-24 flex flex-col items-center w-full">
        <button
          type="button"
          onClick={() => void logout()}
          class="h-16 w-full mx-auto flex items-center justify-center hover:bg-red-200 cursor-pointer tooltip tooltip-right text-base-content"
          data-tip={t("sidebar-tooltip-logout")}
          aria-label={t("sidebar-tooltip-logout")}
        >
          <Icon name="logout" />
        </button>
      </div>
    </aside>
  );
}
