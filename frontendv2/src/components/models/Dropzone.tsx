import { createSignal, For, onCleanup, Show } from "solid-js";
import { Icon } from "~/components/icons/Icon";
import { useI18n } from "~/lib/i18n";
import { notify } from "~/lib/toast";
import { humanFileSize, isSameFile } from "~/lib/utils";

export const MIN_TRAINING_PHOTOS = 10;
const ACCEPTED = ["image/png", "image/jpeg"];

/**
 * Photo picker for a new replica (training_models/dropzone.html + the file
 * handling of the Alpine `createModelForm` store). Click or drop to add
 * PNG/JPEG files, drag thumbnails to reorder, remove with the trash button.
 *
 * Fixes over the old version: preview object URLs are revoked when a file is
 * removed (they leaked on every re-render), and the broken video preview branch
 * (it called an undefined `loadFile`) is gone since only images are accepted.
 */
export function Dropzone(props: { files: File[]; onChange: (files: File[]) => void }) {
  const { t } = useI18n();
  const [highlight, setHighlight] = createSignal(false);
  const [dragging, setDragging] = createSignal<number | null>(null);
  const [dropping, setDropping] = createSignal<number | null>(null);

  const addFiles = (incoming: File[]) => {
    const images = incoming.filter((f) => ACCEPTED.includes(f.type));
    if (images.length < incoming.length) {
      notify.error(t("studio-dropzone-skipped-non-images", { count: incoming.length - images.length }));
    }
    const fresh = images.filter((f) => !props.files.some((existing) => isSameFile(existing, f)));
    if (fresh.length < images.length) {
      notify.warn(t("studio-dropzone-skipped-duplicates", { count: images.length - fresh.length }));
    }
    if (fresh.length) props.onChange([...props.files, ...fresh]);
  };

  const onInput = (e: Event & { currentTarget: HTMLInputElement }) => {
    addFiles(Array.from(e.currentTarget.files ?? []));
    e.currentTarget.value = "";
  };

  const onDropFiles = (e: DragEvent) => {
    e.preventDefault();
    setHighlight(false);
    if (dragging() === null && e.dataTransfer?.files.length) addFiles(Array.from(e.dataTransfer.files));
  };

  const reorder = (e: DragEvent) => {
    e.preventDefault();
    const from = dragging();
    const to = dropping();
    if (from !== null && to !== null && from !== to) {
      const next = [...props.files];
      const [moved] = next.splice(from, 1);
      next.splice(to, 0, moved);
      props.onChange(next);
    }
    setDragging(null);
    setDropping(null);
  };

  const remove = (index: number) => props.onChange(props.files.filter((_, i) => i !== index));

  const missing = () => MIN_TRAINING_PHOTOS - props.files.length;

  return (
    <div class="bg-base-100 rounded w-full my-8">
      <div class="relative flex flex-col p-4 text-base-content/80 border border-gray-300 rounded">
        <div
          class="relative flex flex-col text-base-content/80 border border-dashed rounded cursor-pointer"
          classList={{
            "border-primary ring-4 ring-primary ring-inset": highlight(),
            "border-gray-300": !highlight(),
          }}
          onDragOver={(e) => {
            e.preventDefault();
            if (dragging() === null) setHighlight(true);
          }}
          onDragLeave={() => setHighlight(false)}
          onDrop={onDropFiles}
        >
          <input
            accept="image/png, image/jpeg"
            type="file"
            multiple
            class="absolute inset-0 z-50 w-full h-full p-0 m-0 outline-none opacity-0 cursor-pointer"
            onChange={onInput}
            title=""
          />
          <div class="cursor-pointer p-12 flex justify-center bg-base-100 border border-dashed border-base-300 rounded-xl hover:border-neutral pointer-events-none">
            <div class="text-center pointer-events-none">
              <Icon name="dropzone" />
              <div class="mt-4 flex flex-wrap justify-center text-sm text-base-content/80">
                <span class="pe-1 font-medium text-base-content">{t("dropzone-prompt-prefix")}</span>
                <span class="link link-primary font-semibold">{t("dropzone-prompt-browse")}</span>
              </div>
              <p class="mt-1 text-xs text-base-content/60">
                <span
                  class="font-semibold"
                  classList={{
                    "text-error": props.files.length > 0 && missing() > 0,
                    "text-green-700": missing() <= 0,
                  }}
                >
                  {missing() <= 0
                    ? t("studio-dropzone-enough")
                    : t("studio-dropzone-missing", { count: missing() })}
                </span>
              </p>
            </div>
          </div>
        </div>

        <Show when={props.files.length > 0}>
          <div
            class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 gap-4 mt-4"
            onDrop={reorder}
            onDragOver={(e) => {
              e.preventDefault();
              if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
            }}
          >
            <For each={props.files}>
              {(file, index) => {
                const url = URL.createObjectURL(file);
                onCleanup(() => URL.revokeObjectURL(url));
                return (
                  <div
                    class="relative flex flex-col items-center overflow-hidden text-center bg-base-200 border border-base-300 rounded cursor-move select-none"
                    classList={{ "border-primary ring-2 ring-primary": dragging() === index() }}
                    style={{ "padding-top": "100%" }}
                    draggable="true"
                    onDragStart={(e) => {
                      setDragging(index());
                      if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
                    }}
                    onDragEnd={() => setDragging(null)}
                  >
                    <button
                      class="absolute top-0 right-0 z-50 p-1 bg-base-100 rounded-bl focus:outline-none hover:bg-error hover:text-error-content transition-colors"
                      type="button"
                      aria-label={t("studio-dropzone-remove")}
                      onClick={() => remove(index())}
                    >
                      <svg class="w-4 h-4" xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                        <path
                          stroke-linecap="round"
                          stroke-linejoin="round"
                          stroke-width="2"
                          d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16"
                        />
                      </svg>
                    </button>

                    <img
                      class="absolute inset-0 z-0 object-cover w-full h-full border-4 border-base-100 rounded"
                      src={url}
                      alt={file.name}
                    />

                    <div class="absolute bottom-0 left-0 right-0 flex flex-col p-2 text-xs bg-base-100/50">
                      <span class="w-full font-bold text-base-content truncate">{file.name}</span>
                      <span class="text-xs text-base-content/80">{humanFileSize(file.size)}</span>
                    </div>

                    <div
                      class="absolute inset-0 z-40 transition-colors duration-300"
                      classList={{ "bg-primary/50": dropping() === index() && dragging() !== index() }}
                      onDragEnter={() => setDropping(index())}
                      onDragLeave={() => setDropping(null)}
                    />
                  </div>
                );
              }}
            </For>
          </div>
        </Show>
      </div>
    </div>
  );
}
