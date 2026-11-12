import { createSignal, Show } from "solid-js";
import { Modal } from "~/components/common/Modal";
import { Icon } from "~/components/icons/Icon";
import { deleteImage, imageDownloadUrl, restoreImage, toggleFavorite } from "~/lib/api/api";
import { useI18n } from "~/lib/i18n";
import { errorMessage, notify } from "~/lib/toast";
import type { Image } from "~/lib/types";
import { downloadFile, imageSrc } from "~/lib/utils";

interface ImageDialogProps {
  image: Image;
  open: boolean;
  onClose: () => void;
  /** Deleted album: show "Restore" instead of "Delete". */
  inTrash: boolean;
  onChange: (image: Image) => void;
  onRemoved: (pid: string) => void;
}

/**
 * Full-size view with Download / Favorite / Delete-or-Restore
 * (image_card_dialog.html + cards/partials/{favorite,delete}_button.html).
 */
export function ImageDialog(props: ImageDialogProps) {
  const { t } = useI18n();
  const [busy, setBusy] = createSignal(false);
  const [src, setSrc] = createSignal(imageSrc(props.image));

  const download = async () => {
    // lib.js special-cased one dev bucket by URL; asking the backend works everywhere.
    let url: string | null = null;
    try {
      url = await imageDownloadUrl(props.image.pid);
    } catch (err) {
      console.error("Could not get download url", err);
    }
    downloadFile(url ?? src(), `${props.image.pid}.${props.image.content_type}`);
  };

  const favorite = async () => {
    setBusy(true);
    try {
      const isFavorite = await toggleFavorite(props.image.pid);
      props.onChange({ ...props.image, is_favorite: isFavorite });
    } catch (err) {
      notify.error(errorMessage(err, t("studio-error-generic")));
    } finally {
      setBusy(false);
    }
  };

  const removeOrRestore = async () => {
    const question = props.inTrash ? t("image-action-confirm-restore") : t("image-action-confirm-delete");
    if (!confirm(question)) return;
    setBusy(true);
    try {
      await (props.inTrash ? restoreImage(props.image.pid) : deleteImage(props.image.pid));
      props.onClose();
      props.onRemoved(props.image.pid);
    } catch (err) {
      notify.error(errorMessage(err, t("studio-error-generic")));
      setBusy(false);
    }
  };

  return (
    <Modal open={props.open} onClose={props.onClose} boxClass="w-11/12 max-w-5xl">
      <img
        class="h-auto max-w-full rounded-lg shadow-md mx-auto"
        src={src()}
        alt={props.image.image_alt}
        onError={() => props.image.image_url_fal && src() !== props.image.image_url_fal && setSrc(props.image.image_url_fal)}
      />
      <div class="flex items-center justify-center sm:justify-end gap-3 mt-4">
        <button type="button" onClick={download} class="btn btn-primary btn-xs md:btn-md">
          {t("studio-image-download")} <Icon name="download" />
        </button>

        <button
          type="button"
          onClick={favorite}
          disabled={busy()}
          class="btn btn-xs md:btn-md"
          classList={{ "btn-secondary": !props.image.is_favorite }}
        >
          <span class="hidden sm:inline">
            {props.image.is_favorite ? t("image-action-remove-favorite") : t("image-action-add-favorite")}
          </span>
          <Icon name="bookmark" />
        </button>

        <Show
          when={props.inTrash}
          fallback={
            <button type="button" onClick={removeOrRestore} disabled={busy()} class="btn btn-error btn-xs md:btn-md">
              <span class="hidden sm:inline">{t("image-action-delete")}</span> <Icon name="trash" />
            </button>
          }
        >
          <button type="button" onClick={removeOrRestore} disabled={busy()} class="btn btn-info btn-xs md:btn-md">
            <span class="hidden sm:inline">{t("image-action-restore")}</span> <Icon name="restore" />
          </button>
        </Show>
      </div>
    </Modal>
  );
}
