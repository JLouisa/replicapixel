import { Title } from "@solidjs/meta";
import { A, createAsync, revalidate } from "@solidjs/router";
import { For, Show } from "solid-js";
import { BuyCreditsButton } from "~/components/common/BuyCreditsButton";
import { EmptyState } from "~/components/common/EmptyState";
import { isTrainingFinal, TrainingModelCard } from "~/components/models/TrainingModelCard";
import { fetchModelStatuses } from "~/lib/api/api";
import { getSession, getTrainingModels } from "~/lib/api/queries";
import { useI18n } from "~/lib/i18n";
import { studio } from "~/lib/links";
import { createPagedList } from "~/lib/paged";
import { useStatusPolling } from "~/lib/polling";

/** /studio/models (training_models_partial.html). */
export default function ModelsPage() {
  const { t } = useI18n();
  const session = createAsync(() => getSession());
  const models = createAsync(() => getTrainingModels());

  // Not paginated: a single "page" so cards can be updated in place.
  const list = createPagedList({
    first: () => {
      const items = models();
      return items ? { items, next_cursor: null } : undefined;
    },
    key: (m) => String(m.id),
    loadAfter: async () => ({ items: [], next_cursor: null }),
  });

  // One request every 8s for all unfinished models (was one per card).
  useStatusPolling({
    items: list.items,
    key: (m) => m.id,
    isPending: (m) => !isTrainingFinal(m.training_status),
    fetch: fetchModelStatuses,
    onUpdate: (m) => {
      list.update(m);
      // A failed training refunds the replica credit.
      if (m.training_status === "Failed") void revalidate(getSession.key);
    },
    intervalMs: 8000,
  });

  return (
    <div class="w-full flex flex-col">
      <Title>{t("training-models-page-title")}</Title>

      <div class="flex flex-col mx-auto items-center justify-center py-4">
        <Show when={(session()?.credits.model_amount ?? 0) >= 1} fallback={<BuyCreditsButton />}>
          <A href={studio.createModel} class="btn btn-neutral">
            {t("training-models-create-replica-button")}
          </A>
        </Show>
      </div>

      <div class="flex-1 overflow-y-auto p-4">
        <Show
          when={list.items().length}
          fallback={<EmptyState class="h-full w-full" message={t("training-models-empty-state-message")} />}
        >
          <div class="w-full max-w-7xl mx-auto grid grid-cols-[repeat(auto-fit,minmax(280px,1fr))] justify-items-center gap-8 mt-5 mb-5">
            <For each={list.items()}>{(model) => <TrainingModelCard model={model} />}</For>
          </div>
        </Show>
      </div>
    </div>
  );
}
