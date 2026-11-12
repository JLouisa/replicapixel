import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { Icon } from "~/components/icons/Icon";
import { setLanguage } from "~/lib/api/api";
import { LANGUAGE_OPTIONS, useI18n } from "~/lib/i18n";
import { errorMessage, notify } from "~/lib/toast";
import type { Lang } from "~/lib/types";

/**
 * Language dropdown (partials/parts/language_menu.html + the Alpine
 * `langSelector` store). Saves through POST /api/auth/language, which also
 * persists the choice for logged-in users, then reloads like before.
 */
export function LanguageMenu() {
  const { lang, t } = useI18n();
  const [open, setOpen] = createSignal(false);
  let root!: HTMLDivElement;

  const current = () => LANGUAGE_OPTIONS.find((o) => o.value === lang())?.short ?? "EN";

  const choose = async (value: Lang) => {
    setOpen(false);
    try {
      await setLanguage(value);
      window.location.reload();
    } catch (err) {
      notify.error(errorMessage(err, t("studio-error-generic")));
    }
  };

  onMount(() => {
    const onClick = (e: MouseEvent) => {
      if (!root.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("click", onClick);
    onCleanup(() => document.removeEventListener("click", onClick));
  });

  return (
    <div ref={root} class="relative inline-block text-left cursor-pointer">
      <button
        type="button"
        onClick={() => setOpen(!open())}
        class="cursor-pointer inline-flex items-center px-4 py-2 font-semibold border rounded-lg shadow-md border-base-300 bg-base-300 text-base-content hover:bg-base-200 hover:border-base-content transition"
        aria-expanded={open()}
        aria-haspopup="menu"
      >
        <Icon name="world" />
        <span class="ml-2">{current()}</span>
        <svg
          class="w-4 h-4 ml-2 -mr-1 hidden sm:inline"
          xmlns="http://www.w3.org/2000/svg"
          fill="none"
          viewBox="0 0 20 20"
          stroke="currentColor"
        >
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M7 7l3-3 3 3m0 6l-3 3-3-3" />
        </svg>
      </button>

      <Show when={open()}>
        <div
          class="absolute right-0 z-50 mt-2 w-32 origin-top-right rounded-lg shadow-lg border border-base-300 bg-base-300 text-base-content"
          role="menu"
        >
          <div class="py-1">
            <For each={LANGUAGE_OPTIONS}>
              {(option) => (
                <button
                  type="button"
                  role="menuitem"
                  class="block w-full text-left px-4 py-2 text-sm hover:bg-base-100"
                  onClick={() => choose(option.value)}
                >
                  {option.label}
                </button>
              )}
            </For>
          </div>
        </div>
      </Show>
    </div>
  );
}
