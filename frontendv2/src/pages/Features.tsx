import { Title } from "@solidjs/meta";
import { createAsync, revalidate } from "@solidjs/router";
import { createSignal, For } from "solid-js";
import { getFeatures } from "~/lib/api/queries";
import { addFeature, voteFeature } from "~/lib/api/api";
import { useI18n } from "~/lib/i18n";
import { errorMessage, notify } from "~/lib/toast";
import type { Feature, FeatureStatus } from "~/lib/types";

const badge: Record<FeatureStatus, string> = {
  Completed: "badge-success",
  InProgress: "badge-primary",
  Suggested: "badge-info",
  Planned: "badge-accent",
  Rejected: "badge-error",
};

/** vote_count_partial.html: optimistic toggle, reverted if the request fails. */
function VoteButton(props: { feature: Feature }) {
  const { t } = useI18n();
  const [voted, setVoted] = createSignal(props.feature.is_voted);
  const [votes, setVotes] = createSignal(props.feature.votes);
  const [busy, setBusy] = createSignal(false);

  const toggle = async () => {
    const before = { voted: voted(), votes: votes() };
    setVoted(!before.voted);
    setVotes(before.votes + (before.voted ? -1 : 1));
    setBusy(true);
    try {
      // The server answers with the real count; use it over the optimistic guess.
      const updated = await voteFeature(props.feature.id);
      setVoted(updated.is_voted);
      setVotes(updated.votes);
    } catch (err) {
      setVoted(before.voted);
      setVotes(before.votes);
      notify.error(errorMessage(err, t("studio-error-generic")));
    } finally {
      setBusy(false);
    }
  };

  return (
    <button type="button" disabled={busy()} onClick={toggle} class="btn btn-sm" classList={{ "btn-secondary": voted() }}>
      <svg xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 24 24" stroke-width="1.5" stroke="currentColor" class="w-4 h-4 mr-1">
        <path stroke-linecap="round" stroke-linejoin="round" d="M4.5 15.75l7.5-7.5 7.5 7.5" />
      </svg>
      {votes()}
    </button>
  );
}

/** feature_piece.html */
function FeatureItem(props: { feature: Feature }) {
  const { t } = useI18n();
  return (
    <div class="card bg-base-100 shadow-lg">
      <div class="card-body p-6">
        <div class="flex justify-between items-start gap-4">
          <div class="flex-grow">
            <div class="flex items-center gap-2 mb-2 flex-wrap">
              <h3 class="font-semibold">{props.feature.title}</h3>
              <span class={`badge badge-soft ${badge[props.feature.status] ?? ""}`}>{props.feature.status}</span>
            </div>
            <p class="text-base-content/80">{props.feature.description}</p>
          </div>
          <div class="flex-shrink-0 tooltip tooltip-left" data-tip={t("studio-features-likes")}>
            <VoteButton feature={props.feature} />
          </div>
        </div>
      </div>
    </div>
  );
}

/** feature_form.html */
function FeatureForm() {
  const { t } = useI18n();
  const [submitting, setSubmitting] = createSignal(false);

  const submit = async (e: SubmitEvent) => {
    e.preventDefault();
    const form = e.currentTarget as HTMLFormElement;
    const data = new FormData(form);
    setSubmitting(true);
    try {
      await addFeature(String(data.get("title") ?? ""), String(data.get("description") ?? ""));
      form.reset();
      notify.success(t("studio-features-thanks"));
      await revalidate(getFeatures.key);
    } catch (err) {
      notify.error(errorMessage(err, t("studio-error-generic")));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <form onSubmit={submit}>
      <div class="form-control w-full">
        <label class="label" for="feature-title">
          <span class="label-text">{t("feature-form-label-title")}</span>
        </label>
        <input
          id="feature-title"
          name="title"
          type="text"
          required
          maxLength={30}
          placeholder={t("feature-form-placeholder-title")}
          class="input input-bordered w-full"
        />
      </div>
      <div class="form-control w-full mt-4">
        <label class="label" for="feature-description">
          <span class="label-text">{t("feature-form-label-description")}</span>
        </label>
        <textarea
          id="feature-description"
          name="description"
          required
          maxLength={140}
          class="textarea textarea-bordered h-24 w-full"
          placeholder={t("feature-form-placeholder-description")}
        />
      </div>
      <div class="card-actions justify-end mt-6">
        <button type="submit" disabled={submitting()} class="btn btn-primary w-full">
          {t("feature-form-button-submit")}
        </button>
      </div>
    </form>
  );
}

/** /studio/features (features_partial.html). */
export default function FeaturesPage() {
  const { t } = useI18n();
  const features = createAsync(() => getFeatures());

  return (
    <div class="max-w-7xl mx-auto">
      <Title>{t("features-script-page-title")}</Title>
      <div class="flex items-center justify-center mb-8">
        <h1 class="text-2xl font-bold md:text-3xl">{t("features-page-title")}</h1>
      </div>

      <div class="flex flex-col md:flex-row gap-8">
        <div class="card bg-base-100 shadow-xl self-start">
          <div class="card-body">
            <h2 class="card-title text-xl font-semibold mb-4">{t("features-card-title")}</h2>
            <FeatureForm />
          </div>
        </div>

        <div class="space-y-6 flex-1">
          <For
            each={features()}
            fallback={<div class="text-center text-base-content/60 p-10">{t("features-empty-state-message")}</div>}
          >
            {(feature) => <FeatureItem feature={feature} />}
          </For>
        </div>
      </div>
    </div>
  );
}
