import { createEffect, createSignal, Show } from "solid-js";
import { Modal } from "~/components/common/Modal";
import { deleteVideo } from "~/lib/api/api";
import { useI18n } from "~/lib/i18n";
import { errorMessage, notify } from "~/lib/toast";
import type { Video } from "~/lib/types";
import { videoFileName } from "~/lib/utils";

/**
 * Player modal (video_card_dialog.html). The old version was one static
 * <dialog> filled in by videoDialog() through getElementById and string
 * arguments in an inline onclick, which broke on quotes in titles or prompts.
 * Here the selected video is just a prop.
 */
export function VideoDialog(props: { video: Video | null; onClose: () => void; onDeleted: (pid: string) => void }) {
  const { t } = useI18n();
  const [deleting, setDeleting] = createSignal(false);
  let player: HTMLVideoElement | undefined;

  createEffect(() => {
    if (props.video && player) player.volume = 0.5;
  });

  const close = () => {
    player?.pause();
    props.onClose();
  };

  const remove = async () => {
    const video = props.video;
    if (!video || !confirm(t("studio-video-confirm-delete"))) return;
    setDeleting(true);
    try {
      await deleteVideo(video.pid);
      close();
      props.onDeleted(video.pid);
    } catch (err) {
      notify.error(errorMessage(err, t("studio-error-generic")));
    } finally {
      setDeleting(false);
    }
  };

  return (
    <Modal open={!!props.video} onClose={close} boxClass="w-full max-w-7xl bg-white rounded-2xl shadow-md overflow-hidden p-0">
      <Show when={props.video}>
        {(video) => (
          <>
            <div class="relative aspect-video">
              <video
                ref={player}
                class="w-full aspect-video"
                controls
                preload="none"
                playsinline
                src={video().video_url ?? undefined}
                poster={video().thumbnail_url ?? undefined}
              >
                {t("studio-video-unsupported")}
              </video>
            </div>
            <div class="p-4 space-y-2">
              <h3 class="text-lg font-semibold text-gray-800">{video().title}</h3>
              <p class="text-sm text-gray-500">
                {t("studio-video-prompt")} <span class="text-gray-700">{video().user_prompt}</span>
              </p>
              <div class="flex justify-between text-sm text-gray-500">
                <span>
                  {t("studio-video-duration")} {video().duration}
                </span>
              </div>
              <div class="flex justify-end gap-2 pt-2">
                <Show when={video().video_url}>
                  {(url) => (
                    <a
                      href={url()}
                      download={videoFileName(video().title)}
                      class="px-3 py-1 rounded-md text-sm text-white bg-green-600 hover:bg-green-700 cursor-pointer"
                    >
                      {t("studio-video-download")}
                    </a>
                  )}
                </Show>
                <button
                  type="button"
                  disabled={deleting()}
                  onClick={remove}
                  class="px-3 py-1 rounded-md text-sm text-white bg-red-600 hover:bg-red-700 cursor-pointer disabled:opacity-60"
                >
                  {t("studio-video-delete")}
                </button>
              </div>
            </div>
          </>
        )}
      </Show>
    </Modal>
  );
}
