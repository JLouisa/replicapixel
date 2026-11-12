import { Match, Switch, type JSX } from "solid-js";
import { useI18n } from "~/lib/i18n";
import type { Video } from "~/lib/types";

const PLACEHOLDER = "https://placehold.co/600x338?text=Video";

export const isVideoPending = (v: Video) => v.status === "Pending" || v.status === "Processing";

function Card(props: { video: Video; thumbnail?: string; status: JSX.Element; note?: string; onClick?: () => void }) {
  const { t } = useI18n();
  return (
    <div
      class="w-full max-w-sm rounded-xl overflow-hidden shadow-md bg-base-100 border border-base-300 hover:shadow-xl transition-shadow duration-200"
      classList={{ "cursor-pointer": !!props.onClick }}
      onClick={() => props.onClick?.()}
      role={props.onClick ? "button" : undefined}
    >
      <div class="relative pb-[56.25%] bg-base-200">
        <img
          src={props.thumbnail || PLACEHOLDER}
          alt=""
          class="absolute top-0 left-0 w-full h-full object-cover"
          loading="lazy"
        />
        <span class="absolute bottom-1 right-1 bg-black/70 text-xs text-white px-1.5 py-0.5 rounded">
          {props.video.duration}
        </span>
      </div>
      <div class="p-4 flex gap-3">
        <div class="flex flex-col">
          <h3 class="text-base font-semibold line-clamp-2">{props.video.title}</h3>
          <div class="flex items-center gap-2">
            {t("studio-video-status")} {props.status}
          </div>
          {props.note && <p class="text-xs text-base-content/70 mt-1">{props.note}</p>}
        </div>
      </div>
    </div>
  );
}

/**
 * One cell of the video gallery, chosen by status like video_router.html.
 * The video page polls all in-progress videos in one request.
 */
export function VideoCard(props: { video: Video; onOpen: (v: Video) => void }) {
  const { t } = useI18n();
  const pending = () => props.video.status === "Pending";
  return (
    <Switch>
      <Match when={props.video.status === "Completed"}>
        <Card
          video={props.video}
          thumbnail={props.video.thumbnail_url ?? undefined}
          onClick={() => props.onOpen(props.video)}
          status={
            <>
              <span class="status status-success" />
              <span class="text-sm text-green-600 font-medium">{props.video.status}</span>
            </>
          }
        />
      </Match>
      <Match when={isVideoPending(props.video)}>
        <Card
          video={props.video}
          status={
            <>
              <span class="status animate-ping" classList={{ "status-info": pending(), "status-warning": !pending() }} />
              <span class="text-sm font-medium" classList={{ "text-blue-700": pending(), "text-yellow-600": !pending() }}>
                {props.video.status}
              </span>
            </>
          }
        />
      </Match>
      <Match when={props.video.status === "Failed"}>
        <Card
          video={props.video}
          note={t("studio-video-failed")}
          status={<span class="text-red-600 font-medium">{props.video.status}</span>}
        />
      </Match>
    </Switch>
  );
}
