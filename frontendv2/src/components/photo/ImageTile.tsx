import { createSignal, Match, Show, Switch } from "solid-js";
import { Icon } from "~/components/icons/Icon";
import { deleteImage } from "~/lib/api/api";
import { useI18n } from "~/lib/i18n";
import { errorMessage, notify } from "~/lib/toast";
import type { Image } from "~/lib/types";
import { imageSrc } from "~/lib/utils";
import { ImageDialog } from "./ImageDialog";

interface TileProps {
  image: Image;
  inTrash: boolean;
  onRemoved: (pid: string) => void;
}

/** Still generating: Pending (or any status other than the ones below). */
export const isImagePending = (img: Image) => img.image_status !== "Completed" && img.image_status !== "Failed";

/**
 * Completed, or Processing (fal.ai finished; the server's ImageCopyWorker is
 * copying it to S3, so it shows from the fal url until then).
 */
function ImageThumb(props: TileProps) {
  const [open, setOpen] = createSignal(false);
  // Favorite state is kept here: pushing it into the list would remount the
  // tile and close the dialog the user is looking at.
  const [image, setImage] = createSignal(props.image);
  const [src, setSrc] = createSignal(imageSrc(props.image));
  const fallBackToFal = () => {
    const fal = image().image_url_fal;
    if (fal && src() !== fal) setSrc(fal);
  };

  return (
    <div class="relative select-none aspect-square rounded-lg shadow-md overflow-hidden bg-base-200">
      <img
        class="absolute inset-0 w-full h-full object-cover cursor-pointer duration-300 ease-in-out hover:scale-105"
        src={src()}
        alt={image().image_alt}
        loading="lazy"
        onClick={() => setOpen(true)}
        onError={fallBackToFal}
      />
      {/* Mounted only while open; the old markup carried one hidden <dialog> per image. */}
      <Show when={open()}>
        <ImageDialog
          image={image()}
          open
          onClose={() => setOpen(false)}
          inTrash={props.inTrash}
          onChange={setImage}
          onRemoved={props.onRemoved}
        />
      </Show>
    </div>
  );
}

/** cards/card_loading.html. The album polls all pending images in one request. */
function LoadingTile() {
  const { t } = useI18n();
  return (
    <div class="relative select-none flex items-center justify-center aspect-square rounded-lg shadow-md overflow-hidden bg-neutral animate-pulse">
      <Icon name="placeholderImg" />
      <span class="sr-only">{t("sr-loading")}</span>
    </div>
  );
}

/**
 * A failed generation. The Tera dashboard rendered nothing, so the image just
 * vanished; the backend already refunds the credit, and now the user sees that.
 */
function FailedTile(props: TileProps) {
  const { t } = useI18n();
  const [busy, setBusy] = createSignal(false);
  const remove = async () => {
    setBusy(true);
    try {
      await deleteImage(props.image.pid);
      props.onRemoved(props.image.pid);
    } catch (err) {
      notify.error(errorMessage(err, t("studio-error-generic")));
      setBusy(false);
    }
  };
  return (
    <div class="relative select-none flex flex-col items-center justify-center gap-2 p-3 text-center aspect-square rounded-lg border border-error/40 bg-error/10">
      <span class="text-error font-semibold text-sm">{t("studio-image-failed")}</span>
      <span class="text-xs text-base-content/70">{t("studio-image-refunded")}</span>
      <Show when={!props.inTrash}>
        <button type="button" class="btn btn-xs btn-ghost" disabled={busy()} onClick={remove}>
          {t("studio-image-remove-failed")}
        </button>
      </Show>
    </div>
  );
}

/** One gallery cell, chosen by status like photo_router.html. */
export function ImageTile(props: TileProps) {
  return (
    <Switch fallback={<LoadingTile />}>
      <Match when={props.image.image_status === "Completed" || props.image.image_status === "Processing"}>
        <ImageThumb {...props} />
      </Match>
      <Match when={props.image.image_status === "Failed"}>
        <FailedTile {...props} />
      </Match>
    </Switch>
  );
}
