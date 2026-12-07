import { revalidate } from "@solidjs/router";
import { createSignal, Show } from "solid-js";
import { BuyCreditsButton } from "~/components/common/BuyCreditsButton";
import { SlidersIcon } from "~/components/photo/CreateImageForm";
import { generateVideo } from "~/lib/api/api";
import { getSession } from "~/lib/api/queries";
import { useI18n } from "~/lib/i18n";
import { errorMessage, notify } from "~/lib/toast";
import type { Video } from "~/lib/types";
import { autoResize } from "~/lib/utils";

const fieldClass =
  "block w-full resize-none min-h-[50px] max-h-[200px] px-0 text-sm bg-transparent border-0 focus:ring-0 focus:outline-none text-base-content placeholder-base-content/60 overflow-auto";

/**
 * Floating video prompt bar (create_video_form.html + the Alpine
 * `videoGenForm` store). The disabled +/- duration buttons are gone: the
 * length is fixed server-side, so it is just shown. Length and cost come from
 * the backend (/api/v2/config); below the cost the form is disabled, as the
 * backend would refuse.
 */
export function CreateVideoForm(props: {
  credits: number;
  cost: number;
  seconds: number;
  onGenerated: (videos: Video[]) => void;
}) {
  const { t } = useI18n();
  const [advancedOpen, setAdvancedOpen] = createSignal(false);
  const [loading, setLoading] = createSignal(false);
  const outOfCredits = () => props.credits < props.cost;
  const disabled = () => loading() || outOfCredits();

  const submit = async (e: SubmitEvent) => {
    e.preventDefault();
    if (disabled()) return;
    const form = e.currentTarget as HTMLFormElement;
    const data = new FormData(form);
    const prompt = String(data.get("prompt") ?? "").trim();
    // The old store set isLoading before this check and never reset it.
    if (!prompt) return notify.error(t("studio-image-prompt-required"));

    setAdvancedOpen(false);
    setLoading(true);
    try {
      const result = await generateVideo({
        name: String(data.get("name") ?? ""),
        prompt,
        negative_prompt: String(data.get("negative_prompt") ?? "").trim() || null,
        aspect_ratio: String(data.get("aspect_ratio") ?? "widescreen"),
        enhance_prompt: false,
        generate_audio: data.has("generate_audio"),
      });
      props.onGenerated(result.items);
      notify.success(t("studio-video-started"));
      form.reset();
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
        <div class="w-full max-w-full px-4 rounded-t-lg">
          <label for="video-name" class="sr-only">
            {t("studio-video-title-placeholder")}
          </label>
          <input
            type="text"
            id="video-name"
            name="name"
            class={fieldClass}
            disabled={disabled()}
            placeholder={t("studio-video-title-placeholder")}
          />
        </div>
        <div class="border-b border-base-300" />
        <div class="w-full max-w-full px-4 py-2 rounded-t-lg">
          <label for="video-prompt" class="sr-only">
            {t("create-image-form-prompt-label")}
          </label>
          <textarea
            id="video-prompt"
            name="prompt"
            rows="1"
            class={fieldClass}
            placeholder={t("studio-video-prompt-placeholder")}
            required
            disabled={disabled()}
            onInput={(e) => autoResize(e.currentTarget)}
          />
        </div>

        {/* Hidden, not unmounted, so the fields keep their values and stay in FormData. */}
        <div id="video-advanced-options" class="px-4 pt-3 pb-2 border-t border-base-300" classList={{ hidden: !advancedOpen() }}>
          <h3 class="text-xs text-center font-semibold text-base-content/80">
            {t("create-image-form-advanced-options-title")}
          </h3>
          <div class="w-full max-w-full px-4 rounded-t-lg">
            <label for="negative_prompt" class="sr-only">
              {t("studio-video-negative-placeholder")}
            </label>
            <textarea
              id="negative_prompt"
              name="negative_prompt"
              rows="1"
              class={fieldClass}
              placeholder={t("studio-video-negative-placeholder")}
              disabled={disabled()}
              onInput={(e) => autoResize(e.currentTarget, 100)}
            />
          </div>

          <div class="px-4 pt-3 pb-2 border-t border-base-300 grid grid-cols-1 md:grid-cols-2 gap-x-4 gap-y-4 items-end">
            <div>
              <label for="aspect_ratio" class="block text-xs mb-1 text-base-content/70">
                {t("studio-video-aspect-ratio")}
              </label>
              <select id="aspect_ratio" name="aspect_ratio" class="select select-bordered select-sm w-full bg-base-100" disabled={disabled()}>
                <option value="widescreen" selected>
                  {t("studio-video-widescreen")}
                </option>
                <option value="portrait">{t("studio-video-portrait")}</option>
              </select>
            </div>
            <p class="text-sm text-base-content/70 md:text-center">{t("studio-video-length", { seconds: props.seconds })}</p>
          </div>
        </div>

        <div class="flex items-center justify-between px-3 py-2">
          <button
            type="button"
            class="btn btn-ghost btn-square btn-sm"
            aria-controls="video-advanced-options"
            aria-expanded={advancedOpen()}
            aria-label={t("create-image-form-aria-toggle-advanced")}
            disabled={disabled()}
            onClick={() => setAdvancedOpen(!advancedOpen())}
          >
            <SlidersIcon />
          </button>

          <label class="cursor-pointer flex items-center gap-2 text-base-content/70" for="generate_audio">
            <input type="checkbox" class="checkbox checkbox-accent checkbox-sm" checked id="generate_audio" name="generate_audio" />
            <span class="text-sm">{t("studio-video-audio")}</span>
          </label>

          <Show when={!outOfCredits()} fallback={<BuyCreditsButton compact />}>
            <button type="submit" class="btn btn-accent btn-sm" disabled={disabled()}>
              <Show when={loading()} fallback={t("studio-video-create")}>
                <span class="loading loading-spinner loading-xs" />
              </Show>
            </button>
          </Show>
        </div>
        <Show when={outOfCredits()}>
          <p class="px-4 pb-2 text-xs text-center text-base-content/70">
            {t("studio-video-needs-credits", { cost: props.cost, credits: props.credits })}
          </p>
        </Show>
      </div>
    </form>
  );
}
