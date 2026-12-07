import { Title } from "@solidjs/meta";
import { createAsync } from "@solidjs/router";
import { createSignal, For, Show } from "solid-js";
import { Icon } from "~/components/icons/Icon";
import { PackDialog } from "~/components/packs/PackDialog";
import { getConfig, getPacks, getSession, getTrainingModels } from "~/lib/api/queries";
import { useI18n } from "~/lib/i18n";
import type { Pack } from "~/lib/types";

/** /studio/packs (packs_partial.html + pack_router.html). */
export default function PacksPage() {
  const { t } = useI18n();
  const packs = createAsync(() => getPacks());
  const session = createAsync(() => getSession());
  const config = createAsync(() => getConfig());
  const models = createAsync(() => getTrainingModels());
  const [selected, setSelected] = createSignal<Pack | null>(null);

  const completedModels = () => (models() ?? []).filter((m) => m.training_status === "Completed");

  return (
    // As many 18rem (w-72) cards per row as fit, centred: fixed column counts
    // overflowed the content area, cutting off the first column.
    <div class="w-full grid grid-cols-[repeat(auto-fill,18rem)] justify-center gap-y-20 gap-x-14 mt-10 mb-5">
      <Title>{t("packs-page-title")}</Title>

      <For each={packs()}>
        {(pack) => (
          <button
            type="button"
            class="w-72 text-left bg-base-100 shadow-md rounded-xl duration-500 hover:scale-105 hover:shadow-xl cursor-pointer"
            onClick={() => setSelected(pack)}
          >
            <img src={pack.main_image} alt={t("packs-card-image-alt")} class="h-80 w-72 object-cover rounded-t-xl" loading="lazy" />
            <div class="px-4 py-3 w-72">
              <p class="text-lg text-center font-bold truncate block capitalize">{pack.title}</p>
              <p>{pack.short_description}</p>
              <div class="flex items-center justify-between">
                <span class="text-gray-400 mr-3 uppercase text-xs">
                  {pack.num_images} {t("packs-card-photos-suffix")}
                </span>
                <div class="flex items-center justify-center">
                  <Icon name="credit" />
                  <span class="text-base-content/80 mr-3 uppercase text-xs font-semibold">{pack.credits}</span>
                </div>
              </div>
            </div>
          </button>
        )}
      </For>

      <Show when={config()}>
        {(cfg) => (
          <Show when={selected()} keyed>
            {(pack) => (
              <PackDialog
                pack={pack}
                config={cfg()}
                userCredits={session()?.credits.credit_amount ?? 0}
                models={completedModels()}
                onClose={() => setSelected(null)}
              />
            )}
          </Show>
        )}
      </Show>
    </div>
  );
}
