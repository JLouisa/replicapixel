import { createSignal, onCleanup, onMount } from "solid-js";
import { useI18n } from "~/lib/i18n";
import { links } from "~/lib/links";

/**
 * The gradient "Buy Credits" button (partials/parts/cta_button.html and the
 * navbar copies). Links to the pricing section of the Rust home page; the old
 * htmx swap + sessionStorage scroll hack is just a "#pricing" anchor now.
 * The periodic shine replaces the global shiningBtn() helper.
 */
export function BuyCreditsButton(props: { compact?: boolean }) {
  const { t } = useI18n();
  const [shining, setShining] = createSignal(false);

  onMount(() => {
    let off: ReturnType<typeof setTimeout>;
    const interval = setInterval(() => {
      setShining(true);
      off = setTimeout(() => setShining(false), 1000);
    }, 8000);
    onCleanup(() => {
      clearInterval(interval);
      clearTimeout(off);
    });
  });

  return (
    <a
      href={links.pricing()}
      rel="external"
      class="relative flex flex-row gap-1 overflow-hidden font-semibold text-white bg-gradient-to-r from-violet-500 to-pink-500 rounded-lg shadow-md transition-all duration-150 hover:shadow-lg hover:brightness-110 active:scale-95 active:brightness-90 cursor-pointer"
      classList={{
        "px-2 sm:px-4 py-1 sm:py-2": props.compact,
        "px-4 py-2": !props.compact,
        "animate-shine-active": shining(),
      }}
    >
      <span class="hidden sm:flex">{t("navbar-buy")}</span>
      {t("navbar-credits")}
    </a>
  );
}
