import { Title } from "@solidjs/meta";
import { createAsync, revalidate } from "@solidjs/router";
import { createSignal, For, Show } from "solid-js";
import { EmptyState } from "~/components/common/EmptyState";
import { LoadMore } from "~/components/common/LoadMore";
import { CreateVideoForm } from "~/components/video/CreateVideoForm";
import { isVideoPending, VideoCard } from "~/components/video/VideoCard";
import { VideoDialog } from "~/components/video/VideoDialog";
import { fetchVideos, fetchVideoStatuses } from "~/lib/api/api";
import { getConfig, getSession, getVideos } from "~/lib/api/queries";
import { useI18n } from "~/lib/i18n";
import { createPagedList } from "~/lib/paged";
import { useStatusPolling } from "~/lib/polling";
import type { Video } from "~/lib/types";

/**
 * /studio/video (video_partial.html + video_router.html). Unlike the HTML
 * list, videos that are still generating stay listed after a reload.
 */
export default function VideoPage() {
  const { t } = useI18n();
  const session = createAsync(() => getSession());
  const config = createAsync(() => getConfig());
  const firstPage = createAsync(() => getVideos());
  const [selected, setSelected] = createSignal<Video | null>(null);

  const list = createPagedList({
    first: firstPage,
    key: (v) => v.pid,
    loadAfter: (cursor) => fetchVideos(cursor),
  });

  // One request every 5s for all in-progress videos (was one per card).
  useStatusPolling({
    items: list.items,
    key: (v) => v.pid,
    isPending: isVideoPending,
    fetch: fetchVideoStatuses,
    changed: (a, b) => a.status !== b.status,
    onUpdate: (v) => {
      list.update(v);
      if (v.status === "Failed") void revalidate(getSession.key);
    },
    intervalMs: 5000,
  });

  return (
    <div class="flex flex-1 flex-col px-4 pb-48">
      <Title>{`${config()?.website_name ?? "ReplicaPixel"} | Video`}</Title>

      <Show
        when={list.items().length > 0}
        fallback={<EmptyState class="min-h-[80vh]" message={t("studio-empty-state-message")} />}
      >
        <div class="grid grid-cols-2 md:grid-cols-6 gap-4 w-full self-start">
          <For each={list.items()}>{(video) => <VideoCard video={video} onOpen={setSelected} />}</For>
        </div>
        <LoadMore count={list.items().length} hasMore={list.hasMore()} loading={list.loading()} onLoad={list.loadMore} />
      </Show>

      <VideoDialog video={selected()} onClose={() => setSelected(null)} onDeleted={list.remove} />

      <Show when={config()}>
        {(cfg) => (
          <CreateVideoForm
            credits={session()?.credits.credit_amount ?? 0}
            cost={cfg().video_cost}
            seconds={cfg().video_seconds}
            onGenerated={list.prepend}
          />
        )}
      </Show>
    </div>
  );
}
