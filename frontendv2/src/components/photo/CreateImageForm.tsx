import { revalidate } from "@solidjs/router";
import { createSignal, For, Show } from "solid-js";
import { Icon } from "~/components/icons/Icon";
import { getSession } from "~/lib/api/queries";
import { generateImages } from "~/lib/api/api";
import { useI18n } from "~/lib/i18n";
import { errorMessage, notify } from "~/lib/toast";
import type { AppConfig, Image, TrainingModel } from "~/lib/types";
import { autoResize } from "~/lib/utils";
import { BuyCreditsButton } from "~/components/common/BuyCreditsButton";

const MAX_IMAGES = 20;

function Minus() {
  return (
    <svg class="w-4 h-4" fill="none" stroke="currentColor" stroke-width="1.5" viewBox="0 0 24 24">
      <path stroke-linecap="round" stroke-linejoin="round" d="M19.5 12h-15" />
    </svg>
  );
}
function Plus() {
  return (
    <svg class="w-4 h-4" fill="none" stroke="currentColor" stroke-width="1.5" viewBox="0 0 24 24">
      <path stroke-linecap="round" stroke-linejoin="round" d="M12 4.5v15m7.5-7.5h-15" />
    </svg>
  );
}
export function SlidersIcon() {
  return (
    <svg class="w-5 h-5" xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 24 24" stroke-width="1.5" stroke="currentColor">
      <path
        stroke-linecap="round"
        stroke-linejoin="round"
        d="M10.5 6h9.75M10.5 6a1.5 1.5 0 11-3 0m3 0a1.5 1.5 0 10-3 0M3.75 6H7.5m3 12h9.75m-9.75 0a1.5 1.5 0 01-3 0m3 0a1.5 1.5 0 00-3 0m-3.75 0H7.5m9-6h3.75m-3.75 0a1.5 1.5 0 01-3 0m3 0a1.5 1.5 0 00-3 0m-9.75 0h9.75"
      />
    </svg>
  );
}

/**
 * Floating prompt bar (create_image_partial.html + the Alpine `imageGenForm`
 * store). Sends ONE request for all images (the backend already queues one
 * fal.ai job per image); the old version split it into requests of 4 with
 * 2-second sleeps, so closing the tab midway left a partial batch.
 *
 * With no credits left the bar stays visible but disabled, with a buy button,
 * instead of disappearing.
 */
export function CreateImageForm(props: {
  config: AppConfig;
  models: TrainingModel[];
  credits: number;
  onGenerated: (images: Image[]) => void;
}) {
  const { t } = useI18n();
  const [advancedOpen, setAdvancedOpen] = createSignal(false);
  const [steps, setSteps] = createSignal(28);
  const [requested, setCount] = createSignal(8);
  const [loading, setLoading] = createSignal(false);
  // Defaults to the first completed model, also when the models arrive after mount.
  const [chosenModel, setModelPid] = createSignal<string>();
  const modelPid = () => chosenModel() ?? props.models[0]?.pid ?? "";
  const [imageSize, setImageSize] = createSignal(props.config.image_sizes[0]?.[0] ?? "square_hd");
  const [quality, setQuality] = createSignal(props.config.quality_models[0]?.[0] ?? "high");
  let promptEl!: HTMLTextAreaElement;

  const outOfCredits = () => props.credits < 1;
  /** Never ask for more images than the user can pay for. */
  const maxImages = () => Math.max(1, Math.min(MAX_IMAGES, props.credits));
  const count = () => Math.min(requested(), maxImages());
  const disabled = () => loading() || outOfCredits();

  // The old template skipped the last size in the list ({% if not loop.last %}).
  const sizes = () => props.config.image_sizes.slice(0, -1);
  const modelName = () => props.models.find((m) => m.pid === modelPid())?.name ?? "";

  const submit = async (e: SubmitEvent) => {
    e.preventDefault();
    if (disabled()) return;
    setAdvancedOpen(false);

    const prompt = promptEl.value.trim();
    if (!prompt) return notify.error(t("studio-image-prompt-required"));

    setLoading(true);
    try {
      const result = await generateImages({
        prompt,
        training_model_pid: modelPid() || null,
        num_inference_steps: steps(),
        num_images: count(),
        image_size: imageSize(),
        model: quality(),
      });
      props.onGenerated(result.items);
      notify.success(t("studio-image-started"));
    } catch (err) {
      notify.error(errorMessage(err, t("studio-error-generic")));
    } finally {
      setLoading(false);
      void revalidate(getSession.key);
    }
  };

  return (
    <form
      onSubmit={submit}
      class="fixed bottom-4 left-1/2 -translate-x-1/2 w-full max-w-[calc(100%-2rem)] sm:w-[32rem] md:w-[40rem] lg:w-[48rem] z-10"
    >
      <div class="rounded-lg border border-base-300 bg-base-100 shadow-lg flex flex-col">
        <div class="w-full max-w-full px-4 py-2 rounded-t-lg">
          <label for="prompt" class="sr-only">
            {t("create-image-form-prompt-label")}
          </label>
          <textarea
            ref={promptEl}
            id="prompt"
            name="prompt"
            rows="1"
            class="block w-full resize-none min-h-[50px] max-h-[200px] px-0 text-sm bg-transparent border-0 focus:ring-0 focus:outline-none text-base-content placeholder-base-content/60 overflow-auto"
            placeholder={t("create-image-form-prompt-placeholder")}
            required
            disabled={disabled()}
            onInput={(e) => autoResize(e.currentTarget)}
          />
        </div>

        <Show when={advancedOpen()}>
          <div
            id="advanced-options"
            class="px-4 pt-3 pb-2 border-t border-base-300 grid grid-cols-1 md:grid-cols-2 gap-x-4 gap-y-4"
          >
            <h3 class="text-xs text-center font-semibold text-base-content/80 md:col-span-2">
              {t("create-image-form-advanced-options-title")}
            </h3>

            <div>
              <label for="training_model_pid" class="block text-xs mb-1 text-base-content/70">
                {t("create-image-form-label-model")}
              </label>
              <select
                id="training_model_pid"
                class="select select-bordered select-sm w-full bg-base-100"
                disabled={disabled()}
                value={modelPid()}
                onChange={(e) => setModelPid(e.currentTarget.value)}
              >
                <For each={props.models} fallback={<option value="">{t("create-image-form-no-models-option")}</option>}>
                  {(m) => <option value={m.pid}>{m.name}</option>}
                </For>
              </select>
            </div>

            <div>
              <label for="image_size" class="block text-xs mb-1 text-base-content/70">
                {t("create-image-form-label-image-size")}
              </label>
              <select
                id="image_size"
                class="select select-bordered select-sm w-full bg-base-100"
                disabled={disabled()}
                value={imageSize()}
                onChange={(e) => setImageSize(e.currentTarget.value)}
              >
                <For each={sizes()}>{([value, label]) => <option value={value}>{label}</option>}</For>
              </select>
            </div>

            <div class="md:col-span-2">
              <div class="flex justify-between items-center mb-1">
                <label for="num_inference_steps" class="block text-xs text-base-content/70">
                  {t("create-image-form-label-quality-steps")}
                </label>
                <span class="text-xs font-medium text-base-content/90">{steps()}</span>
              </div>
              <input
                type="range"
                id="num_inference_steps"
                min="1"
                max="50"
                step="1"
                value={steps()}
                onInput={(e) => setSteps(e.currentTarget.valueAsNumber)}
                class="range range-sm w-full"
                disabled={disabled()}
              />
            </div>

            <div class="flex justify-between items-end gap-6 mx-auto">
              <div class="flex flex-col items-center">
                <span class="block text-xs mb-1 text-base-content/70 text-center">
                  {t("create-image-form-label-num-images")}
                </span>
                <div class="flex items-center space-x-2">
                  <button
                    type="button"
                    class="btn btn-sm btn-outline"
                    aria-label={t("create-image-form-aria-decrease-images")}
                    disabled={count() <= 1 || disabled()}
                    onClick={() => setCount(Math.max(1, count() - 1))}
                  >
                    <Minus />
                  </button>
                  <span class="input input-sm input-bordered w-12 text-center tabular-nums bg-base-100">{count()}</span>
                  <button
                    type="button"
                    class="btn btn-sm btn-outline"
                    aria-label={t("create-image-form-aria-increase-images")}
                    disabled={count() >= maxImages() || disabled()}
                    onClick={() => setCount(Math.min(maxImages(), count() + 1))}
                  >
                    <Plus />
                  </button>
                </div>
              </div>

              <div class="flex flex-col items-center">
                <span class="block text-xs mb-1 text-base-content/70 text-center">
                  {t("create-image-form-label-quick-set")}
                </span>
                <div class="flex items-center gap-2">
                  <For each={[1, 12, 20]}>
                    {(n) => (
                      <button
                        type="button"
                        class="btn btn-sm btn-outline"
                        disabled={disabled() || n > maxImages()}
                        onClick={() => setCount(n)}
                      >
                        {n}
                      </button>
                    )}
                  </For>
                </div>
              </div>
            </div>

            <div>
              <label for="image-quality" class="block text-xs mb-1 text-base-content/70">
                {t("create-image-form-label-image-quality")}
              </label>
              <select
                id="image-quality"
                class="select select-bordered select-sm w-full bg-base-100"
                disabled={disabled()}
                value={quality()}
                onChange={(e) => setQuality(e.currentTarget.value)}
              >
                <For each={props.config.quality_models}>{([value, label]) => <option value={value}>{label}</option>}</For>
              </select>
            </div>
          </div>
        </Show>

        <div class="flex items-center justify-between px-3 py-2 border-t border-base-300">
          <button
            type="button"
            class="btn btn-ghost btn-square btn-sm"
            aria-label={t("create-image-form-aria-toggle-advanced")}
            aria-controls="advanced-options"
            aria-expanded={advancedOpen()}
            disabled={disabled()}
            onClick={() => setAdvancedOpen(!advancedOpen())}
          >
            <SlidersIcon />
          </button>

          <div class="flex flex-col items-start justify-center gap-4 mx-2 overflow-hidden sm:flex-row sm:items-center">
            <div
              class="text-lg font-semibold text-base-content truncate flex items-center justify-center gap-2"
              title={t("create-image-form-title-num-images")}
            >
              <span class="w-5 h-5">
                <Icon name="image" />
              </span>
              <span class="font-medium">{count()}</span>
            </div>
            <div
              class="text-xs md:text-lg font-semibold text-base-content truncate flex items-center justify-center gap-2"
              title={t("create-image-form-title-selected-model")}
            >
              <span class="hidden sm:block">
                <Icon name="model" />
              </span>
              <span class="sm:hidden text-xs">{t("create-image-form-model-short-label")}</span>
              <span class="font-medium">{modelName()}</span>
            </div>
          </div>

          <Show
            when={!outOfCredits()}
            fallback={<BuyCreditsButton compact />}
          >
            <button type="submit" class="btn btn-accent btn-sm" disabled={disabled()}>
              <Show when={loading()} fallback={t("create-image-form-submit-button")}>
                <span class="loading loading-spinner loading-xs" />
              </Show>
            </button>
          </Show>
        </div>
        <Show when={outOfCredits()}>
          <p class="px-4 pb-2 text-xs text-center text-base-content/70">{t("studio-out-of-credits")}</p>
        </Show>
      </div>
    </form>
  );
}
