import { revalidate, useNavigate } from "@solidjs/router";
import { createSignal, For, Show, type JSX } from "solid-js";
import { createStore } from "solid-js/store";
import { Icon } from "~/components/icons/Icon";
import { getSession, getTrainingModels } from "~/lib/api/queries";
import { completeModelUpload, requestModelUpload } from "~/lib/api/api";
import { useI18n } from "~/lib/i18n";
import { backendHref, studio } from "~/lib/links";
import { errorMessage, notify } from "~/lib/toast";
import type { AppConfig } from "~/lib/types";
import { capitalize, createZip, downscalePhoto, uploadWithProgress } from "~/lib/utils";
import { Dropzone, MIN_TRAINING_PHOTOS } from "./Dropzone";

const inputClass =
  "appearance-none border px-4 border-gray-100 shadow-sm focus:shadow-md focus:placeholder-gray-600 transition rounded-md w-full py-3 text-gray-600 leading-tight focus:outline-none focus:ring-gray-600";

function Field(props: { label: string; for: string; children: JSX.Element }) {
  return (
    <div class="form-control w-full">
      <label for={props.for} class="label-text mb-1 block">
        {props.label}
      </label>
      {props.children}
    </div>
  );
}

/**
 * "Create Replica" form (training_model_form.html + the Alpine
 * `createModelForm` store). Upload flow, with progress shown at each step:
 *   1. shrink photos to max 2048px and zip them in the browser
 *   2. POST /api/models/upload -> presigned S3 url (creates the model row)
 *   3. PUT the zip straight to S3 from the browser (with upload progress)
 *   4. PATCH /api/models/upload/completed/{pid} -> backend queues fal.ai training
 */
export function CreateModelForm(props: { config: AppConfig }) {
  const { t } = useI18n();
  const navigate = useNavigate();
  const [form, setForm] = createStore({
    name: "",
    age: "",
    sex: "",
    eye_color: "",
    ethnicity: "",
    bald: "",
    based_on: true,
    consent: false,
  });
  const [files, setFiles] = createSignal<File[]>([]);
  const [submitting, setSubmitting] = createSignal(false);
  /** Progress text while submitting; null when idle. */
  const [progress, setProgress] = createSignal<string | null>(null);

  const submit = async (e: SubmitEvent) => {
    e.preventDefault();
    if (submitting()) return;
    if (files().length === 0) return notify.error(t("studio-model-no-files"));
    if (files().length < MIN_TRAINING_PHOTOS) {
      return notify.error(t("studio-model-missing-photos", { count: MIN_TRAINING_PHOTOS - files().length }));
    }
    const age = Number(form.age);
    if (!Number.isFinite(age) || age < 18 || age > 120) return notify.error(t("studio-model-age-range"));

    setSubmitting(true);
    try {
      // Phone photos are often 5-10 MB; shrink them before zipping.
      const total = files().length;
      const prepared: File[] = [];
      for (const [i, file] of files().entries()) {
        setProgress(t("studio-model-preparing", { done: i, total }));
        prepared.push(await downscalePhoto(file));
      }
      setProgress(t("studio-model-preparing", { done: total, total }));
      const zip = await createZip(prepared, form.name);

      const upload = await requestModelUpload({
        name: form.name,
        sex: form.sex,
        age,
        eye_color: form.eye_color,
        ethnicity: form.ethnicity,
        bald: form.bald === "true",
        based_on: form.based_on,
        consent: form.consent,
        file_type: "zip",
      });

      // The mock backend has no S3; everything else is a real presigned PUT.
      setProgress(t("studio-model-uploading", { percent: 0 }));
      if (!upload.pre_url.startsWith("mock:")) {
        await uploadWithProgress(upload.pre_url, zip, upload.file_type, (percent) =>
          setProgress(t("studio-model-uploading", { percent })),
        );
      }

      setProgress(t("studio-model-starting"));
      await completeModelUpload(upload.id);
      notify.success(t("studio-model-created"));
      await revalidate([getTrainingModels.key, getSession.key]);
      navigate(studio.models);
    } catch (err) {
      notify.error(errorMessage(err, t("studio-error-generic")));
      setSubmitting(false);
      setProgress(null);
    }
  };

  const select = (
    id: string,
    key: "sex" | "eye_color" | "ethnicity" | "bald",
    placeholder: string,
    options: [value: string, label: string][],
  ) => (
    <select
      id={id}
      class={`${inputClass} cursor-pointer`}
      required
      value={form[key]}
      onChange={(e) => setForm(key, e.currentTarget.value)}
    >
      <option value="" disabled>
        {placeholder}
      </option>
      <For each={options}>{([value, label]) => <option value={value}>{label}</option>}</For>
    </select>
  );

  return (
    <div class="py-6 sm:py-12 px-2 sm:px-6">
      <div class="w-full max-w-2xl mx-auto">
        <form class="bg-base-100 shadow-lg rounded-xl p-6 md:p-8" onSubmit={submit}>
          <div class="mb-2 text-center">
            <div class="inline-flex items-center justify-center w-16 h-16 bg-primary/10 text-primary rounded-full mb-4">
              <svg
                xmlns="http://www.w3.org/2000/svg"
                width="28"
                height="28"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
                <polyline points="17 8 12 3 7 8" />
                <line x1="12" y1="3" x2="12" y2="15" />
              </svg>
            </div>
            <h1 class="text-3xl font-bold text-base-content">{t("create-model-title")}</h1>
          </div>

          <div class="space-y-4">
            <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
              <Field label={t("studio-model-label-name")} for="name">
                <input
                  id="name"
                  class={inputClass}
                  type="text"
                  placeholder={t("create-model-placeholder-name")}
                  required
                  minLength={2}
                  value={form.name}
                  onInput={(e) => setForm("name", e.currentTarget.value)}
                />
              </Field>
              <Field label={t("studio-model-label-age")} for="age">
                <input
                  id="age"
                  class={inputClass}
                  type="number"
                  placeholder={t("create-model-placeholder-age")}
                  min="18"
                  max="120"
                  required
                  value={form.age}
                  onInput={(e) => setForm("age", e.currentTarget.value)}
                />
              </Field>
            </div>

            <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
              <Field label={t("studio-model-label-sex")} for="sex">
                {select(
                  "sex",
                  "sex",
                  t("create-model-select-sex"),
                  props.config.create_model.sex.map((s) => [s, capitalize(s)]),
                )}
              </Field>
              <Field label={t("studio-model-label-eye-color")} for="eyeColor">
                {select(
                  "eyeColor",
                  "eye_color",
                  t("create-model-select-eye-color"),
                  props.config.create_model.eye_color.map((c) => [c, capitalize(c)]),
                )}
              </Field>
            </div>

            <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
              <Field label={t("studio-model-label-ethnicity")} for="ethnicity">
                {select(
                  "ethnicity",
                  "ethnicity",
                  t("create-model-select-ethnicity"),
                  props.config.create_model.ethnicity.map((e) => [e, e]),
                )}
              </Field>
              <Field label={t("studio-model-label-bald")} for="bald">
                {select("bald", "bald", t("create-model-select-bald"), [
                  ["true", t("create-model-yes")],
                  ["false", t("create-model-no")],
                ])}
              </Field>
            </div>

            <div class="w-full my-8">
              <div class="space-y-2 text-base">
                <p class="font-medium">{t("studio-model-tips-title")}</p>
                <ul class="list-disc list-inside space-y-1">
                  <li>{t("studio-model-tip-smiling")}</li>
                  <li>{t("studio-model-tip-serious")}</li>
                  <li>{t("studio-model-tip-expressions")}</li>
                </ul>
              </div>
              <Dropzone files={files()} onChange={setFiles} />
            </div>

            <label class="label cursor-pointer justify-start gap-3">
              <input
                class="checkbox checkbox-primary"
                type="checkbox"
                checked={form.based_on}
                onChange={(e) => setForm("based_on", e.currentTarget.checked)}
              />
              <span class="label-text text-base-content/90">{t("create-model-label-real-person")}</span>
            </label>
          </div>

          <div class="space-y-4 pt-2">
            <label class="label cursor-pointer items-start p-0">
              <input
                class="checkbox checkbox-primary checkbox-sm sm:checkbox-md mt-1 mr-2 shrink-0"
                type="checkbox"
                required
                checked={form.consent}
                onChange={(e) => setForm("consent", e.currentTarget.checked)}
              />
              <span class="label-text text-xs sm:text-sm text-base-content/90 flex flex-col min-[380px]:flex-row min-[380px]:flex-wrap min-[380px]:items-baseline min-[380px]:gap-x-1">
                <span>{t("create-model-consent-prefix")}</span>
                <a
                  href={backendHref(props.config.policy.model_consent)}
                  target="_blank"
                  class="link link-primary hover:link-hover font-medium"
                >
                  <span class="min-[380px]:hidden">{t("create-model-consent-link-short")}</span>
                  <span class="hidden min-[380px]:inline">{t("create-model-consent-link-full")}</span>
                </a>
                <span class="text-error ml-1">*</span>
              </span>
            </label>

            <button
              type="submit"
              disabled={submitting()}
              class="btn btn-primary w-full mt-4 flex items-center justify-center gap-2"
            >
              {submitting() ? (
                <span class="loading loading-spinner loading-sm" />
              ) : (
                <span class="size-5">
                  <Icon name="upload" />
                </span>
              )}
              <span class="inline min-[400px]:hidden">{t("create-model-button-short")}</span>
              <span class="hidden min-[400px]:inline">{t("create-model-button-full")}</span>
            </button>
            <Show when={progress()}>
              <p class="text-sm text-center text-base-content/80" role="status" aria-live="polite">
                {progress()}
              </p>
            </Show>
          </div>
        </form>
      </div>
    </div>
  );
}
