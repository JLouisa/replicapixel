import { Title } from "@solidjs/meta";
import { createAsync, revalidate } from "@solidjs/router";
import { For, Show } from "solid-js";
import { EmptyState } from "~/components/common/EmptyState";
import { LoadMore } from "~/components/common/LoadMore";
import { fetchImages, fetchImageStatuses } from "~/lib/api/api";
import { getConfig, getImages, getSession, getTrainingModels } from "~/lib/api/queries";
import { useI18n } from "~/lib/i18n";
import { createPagedList } from "~/lib/paged";
import { useStatusPolling } from "~/lib/polling";
import type { Album } from "~/lib/types";
import { CreateImageForm } from "./CreateImageForm";
import { ImageTile, isImagePending } from "./ImageTile";

/**
 * /studio/photo, /studio/album/favorite and /studio/album/deleted
 * (photo_partial.html + photo_router.html). The generation bar shows in the
 * main album; with no credits it is shown disabled with a buy button.
 */
export function AlbumPage(props: { album: Album }) {
  const { t } = useI18n();
  const session = createAsync(() => getSession());
  const config = createAsync(() => getConfig());
  const models = createAsync(() => getTrainingModels());
  const firstPage = createAsync(() => getImages(props.album));

  const list = createPagedList({
    first: firstPage,
    key: (img) => img.pid,
    loadAfter: (cursor) => fetchImages(props.album, cursor),
  });

  // One request every 2s for all generating images (was one per tile). Also
  // catches Processing -> Completed, when the server finished the S3 copy.
  useStatusPolling({
    items: list.items,
    key: (img) => img.pid,
    isPending: (img) => isImagePending(img) || img.image_status === "Processing",
    fetch: fetchImageStatuses,
    changed: (a, b) => a.image_status !== b.image_status,
    onUpdate: (img) => {
      list.update(img);
      // The backend refunded the credit for a failed image.
      if (img.image_status === "Failed") void revalidate(getSession.key);
    },
    intervalMs: 2000,
  });

  const showForm = () => props.album === "all";
  const completedModels = () => (models() ?? []).filter((m) => m.training_status === "Completed");

  return (
    <div class="flex flex-1 flex-col px-4" classList={{ "pb-40": showForm() }}>
      <Title>{`${config()?.website_name ?? "ReplicaPixel"} | Studio`}</Title>

      <Show
        when={list.items().length > 0}
        fallback={<EmptyState class="min-h-[80vh]" message={t("studio-empty-state-message")} />}
      >
        <div class="grid grid-cols-2 md:grid-cols-6 gap-4 w-full self-start">
          <For each={list.items()}>
            {(image) => <ImageTile image={image} inTrash={props.album === "deleted"} onRemoved={list.remove} />}
          </For>
        </div>
        <LoadMore count={list.items().length} hasMore={list.hasMore()} loading={list.loading()} onLoad={list.loadMore} />
      </Show>

      <Show when={showForm() && config()}>
        {(cfg) => (
          <CreateImageForm
            config={cfg()}
            models={completedModels()}
            credits={session()?.credits.credit_amount ?? 0}
            onGenerated={list.prepend}
          />
        )}
      </Show>
    </div>
  );
}
