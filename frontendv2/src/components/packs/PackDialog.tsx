import { revalidate, useNavigate } from "@solidjs/router";
import { createSignal, For, Index, Show } from "solid-js";
import { BuyCreditsButton } from "~/components/common/BuyCreditsButton";
import { Modal } from "~/components/common/Modal";
import { Icon } from "~/components/icons/Icon";
import { getImages, getSession } from "~/lib/api/queries";
import { generatePack } from "~/lib/api/api";
import { useI18n } from "~/lib/i18n";
import { studio } from "~/lib/links";
import { errorMessage, notify } from "~/lib/toast";
import type { AppConfig, Pack, TrainingModel } from "~/lib/types";

const selectClass =
  "appearance-none cursor-pointer border px-4 border-gray-100 shadow-sm focus:shadow-md transition rounded-md w-full py-3 text-gray-600 leading-tight focus:outline-none focus:ring-gray-600";

function Gallery(props: { pack: Pack; class: string }) {
  const { t } = useI18n();
  const [main, setMain] = createSignal(props.pack.main_image);
  return (
    <div class={props.class}>
      <img src={main()} alt={t("packs-modal-main-image-alt")} class="w-full h-auto object-cover rounded-lg shadow-lg mb-4" />
      <div class="flex gap-4 py-4 justify-center overflow-x-auto">
        <For each={(props.pack.images ?? []).slice(0, 5)}>
          {(src) => (
            <img
              src={src}
              loading="lazy"
              alt={t("packs-modal-thumbnail-alt")}
              class="w-24 h-24 object-cover rounded-md cursor-pointer duration-300 ease-in-out hover:scale-105 flex-shrink-0"
              onClick={() => setMain(src)}
            />
          )}
        </For>
      </div>
    </div>
  );
}

interface PackDialogProps {
  pack: Pack;
  onClose: () => void;
  userCredits: number;
  models: TrainingModel[];
  config: AppConfig;
}

/**
 * Pack details + "generate" form (pack_dialog.html). The old dialog was one
 * static element that packDialog() in frontend/lib/utils.ts filled in through
 * getElementById, with every field passed as a quoted string in an inline
 * onclick, which broke on titles or descriptions containing a quote.
 */
export function PackDialog(props: PackDialogProps) {
  const { t } = useI18n();
  const navigate = useNavigate();
  const [submitting, setSubmitting] = createSignal(false);

  // The template rendered the form only above 6 credits, then packDialog()
  // hid it unless credits > pack cost (off by one: the backend accepts exactly
  // enough credits), which could leave an empty space. One rule now.
  const canAfford = () => props.userCredits >= props.pack.credits;
  const sizes = () => props.config.image_sizes.slice(0, -1);
  const features = () =>
    [1, 2, 3, 4].map((n, i) => props.pack.features?.[i] ?? t(`packs-modal-feature-default-${n}`));

  const submit = async (e: SubmitEvent) => {
    e.preventDefault();
    const data = new FormData(e.currentTarget as HTMLFormElement);
    setSubmitting(true);
    try {
      await generatePack({
        pack_pid: props.pack.pid,
        model_pid: String(data.get("model_pid") ?? "") || null,
        image_size: String(data.get("image_size")),
      });
      props.onClose();
      await revalidate([getImages.keyFor("all"), getSession.key]);
      navigate(studio.photo);
    } catch (err) {
      notify.error(errorMessage(err, t("studio-error-generic")));
      setSubmitting(false);
    }
  };

  return (
    <Modal open onClose={props.onClose} boxClass="max-w-7xl relative" closeLabel={t("packs-modal-button-close")}>
      <button
        type="button"
        class="btn btn-sm btn-circle btn-ghost absolute right-2 top-2"
        aria-label={t("packs-modal-button-close")}
        onClick={props.onClose}
      >
        <Icon name="x" />
      </button>
      <div class="bg-base-100">
        <div class="container mx-auto px-2 py-8">
          <div class="flex mx-4">
            <Gallery pack={props.pack} class="w-full md:w-1/2 px-4 mb-8 hidden md:block" />

            <div class="w-full md:w-1/2 px-4">
              <h2 class="text-5xl font-bold mb-2">{props.pack.title}</h2>
              <div class="flex items-center justify-between">
                <Index each={Array(5)}>{() => <Icon name="star" />}</Index>
              </div>
              <div class="mb-4 flex justify-end items-center gap-2">
                <Show when={props.pack.is_popular}>
                  <div class="badge badge-dash badge-secondary">{t("packs-modal-badge-popular")}</div>
                </Show>
                <div class="badge badge-dash badge-info">
                  <span>{props.pack.used}</span>
                  {t("packs-modal-badge-used-suffix")}
                </div>
              </div>

              <Gallery pack={props.pack} class="w-full px-2 mb-8 md:hidden" />

              <p class="mb-6 text-start">{props.pack.full_description}</p>
              <div class="w-full flex items-center justify-start gap-7 text-sm mb-6">
                <div class="flex items-center justify-center gap-2">
                  <Icon name="credit" />
                  <span class="font-medium text-lg">{props.pack.credits}</span>
                </div>
                <div class="flex items-center justify-center gap-2">
                  <Icon name="image" />
                  <span class="font-medium text-lg">{props.pack.num_images}</span>
                </div>
              </div>
              <div>
                <h3 class="text-lg font-semibold mb-2">{t("packs-modal-features-title")}</h3>
                <ul class="list-disc list-inside">
                  <For each={features()}>{(f) => <li>{f}</li>}</For>
                </ul>
              </div>

              <Show
                when={canAfford()}
                fallback={
                  <div class="flex items-center justify-center mt-6">
                    <BuyCreditsButton />
                  </div>
                }
              >
                <form onSubmit={submit} class="mt-6 space-y-4">
                  <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
                    <select name="model_pid" class={selectClass} required aria-label={t("packs-modal-select-model-placeholder")}>
                      <option value="" disabled selected>
                        {t("packs-modal-select-model-placeholder")}
                      </option>
                      <For each={props.models}>{(m) => <option value={m.pid}>{m.name}</option>}</For>
                    </select>
                    <select name="image_size" class={selectClass} required aria-label={t("packs-modal-select-size-placeholder")}>
                      <option value="" disabled selected>
                        {t("packs-modal-select-size-placeholder")}
                      </option>
                      <For each={sizes()}>{([value, label]) => <option value={value}>{label}</option>}</For>
                    </select>
                  </div>
                  <div class="modal-action mt-6 flex items-center justify-center">
                    <button type="submit" disabled={submitting()} class="btn btn-secondary text-black w-full mt-4 sm:mt-2">
                      <Show when={submitting()}>
                        <span class="loading loading-spinner loading-sm" />
                      </Show>
                      {t("packs-modal-button-generate")}
                    </button>
                  </div>
                </form>
              </Show>
            </div>
          </div>
        </div>
      </div>
    </Modal>
  );
}
