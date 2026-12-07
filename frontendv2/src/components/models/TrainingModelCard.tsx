import { Match, Show, Switch } from "solid-js";
import { useI18n } from "~/lib/i18n";
import type { Status, TrainingModel } from "~/lib/types";

const isFinal = (s: Status) => s === "Completed" || s === "Failed";

const cardColors: Partial<Record<Status, string>> = {
  Completed: "bg-green-100 text-green-900",
  Training: "bg-blue-100 text-blue-900",
  Failed: "bg-red-100 text-red-900",
};

const svgProps = {
  xmlns: "http://www.w3.org/2000/svg",
  width: "24",
  height: "24",
  viewBox: "0 0 24 24",
  fill: "none",
  stroke: "currentColor",
  "stroke-width": "2",
  "stroke-linecap": "round",
  "stroke-linejoin": "round",
  class: "w-10 h-10 me-3 text-gray-200 dark:text-gray-400",
} as const;

function PlaceholderIcon(props: { status: Status }) {
  return (
    <Switch
      fallback={
        <svg {...svgProps}>
          <path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2" />
          <circle cx="12" cy="7" r="4" />
        </svg>
      }
    >
      <Match when={props.status === "Completed"}>
        <svg {...svgProps}>
          <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
          <circle cx="9" cy="7" r="4" />
          <polyline points="16 11 18 13 22 9" />
        </svg>
      </Match>
      <Match when={props.status === "Training"}>
        <svg {...svgProps}>
          <circle cx="18" cy="15" r="3" />
          <circle cx="9" cy="7" r="4" />
          <path d="M10 15H6a4 4 0 0 0-4 4v2" />
          <path d="m21.7 16.4-.9-.3" />
          <path d="m15.2 13.9-.9-.3" />
          <path d="m16.6 18.7.3-.9" />
          <path d="m19.1 12.2.3-.9" />
          <path d="m19.6 18.7-.4-1" />
          <path d="m16.8 12.3-.4-1" />
          <path d="m14.3 16.6 1-.4" />
          <path d="m20.7 13.8 1-.4" />
        </svg>
      </Match>
      <Match when={props.status === "Failed"}>
        <svg {...svgProps}>
          <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
          <circle cx="9" cy="7" r="4" />
          <line x1="17" x2="22" y1="8" y2="13" />
          <line x1="22" x2="17" y1="8" y2="13" />
        </svg>
      </Match>
    </Switch>
  );
}

function StatusIndicator(props: { status: Status }) {
  return (
    <Switch
      fallback={
        <>
          <div class="inline-grid *:[grid-area:1/1]">
            <div class="status status-neutral animate-ping" />
            <div class="status status-neutral" />
          </div>
          <span class="text-sm text-gray-500">{props.status}</span>
        </>
      }
    >
      <Match when={props.status === "Completed"}>
        <div class="inline-grid *:[grid-area:1/1]">
          <div class="status status-success" />
        </div>
        <span class="text-sm text-green-700">{props.status}</span>
      </Match>
      <Match when={props.status === "Training"}>
        <div class="inline-grid *:[grid-area:1/1]">
          <div class="status status-info animate-ping" />
          <div class="status status-info" />
        </div>
        <span class="text-sm text-blue-700">{props.status}</span>
      </Match>
      <Match when={props.status === "Failed"}>
        <div class="inline-grid *:[grid-area:1/1]">
          <div aria-label="error" class="status status-error" />
        </div>
        <span class="text-sm text-red-700">{props.status}</span>
      </Match>
    </Switch>
  );
}

export const isTrainingFinal = isFinal;

/**
 * One replica card (training_models_loading_partial.html). The Models page
 * polls all unfinished models in one request and passes updates down.
 */
export function TrainingModelCard(props: { model: TrainingModel }) {
  const { t } = useI18n();
  const model = () => props.model;

  return (
    // `relative` keeps the card's sr-only text inside it; without a positioned
    // parent, cards below the fold made the whole page scroll.
    <div
      class={`relative min-w-48 sm:max-w-72 shadow-md rounded-xl duration-500 hover:scale-105 hover:shadow-xl ${
        cardColors[model().training_status] ?? "bg-white text-gray-900"
      }`}
    >
      <Show
        when={model().thumbnail}
        fallback={
          <div
            role="status"
            class="flex items-center justify-center h-56 max-w-sm rounded-t-lg bg-gray-700"
            classList={{ "animate-pulse": !isFinal(model().training_status) }}
          >
            <PlaceholderIcon status={model().training_status} />
            <span class="sr-only">{t("sr-loading")}</span>
          </div>
        }
      >
        {(src) => <img src={src()} alt="" class="h-40 md:h-80 w-72 object-cover rounded-t-xl" />}
      </Show>
      <div class="px-4 py-3 sm:w-72">
        <p class="text-lg font-bold text-center truncate block capitalize">{model().name}</p>
        <div class="flex items-center justify-center gap-2 mt-2">
          <StatusIndicator status={model().training_status} />
        </div>
      </div>
    </div>
  );
}
