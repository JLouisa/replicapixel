import { Title } from "@solidjs/meta";
import { createAsync } from "@solidjs/router";
import { createSignal, For, Show, type JSX } from "solid-js";
import { Modal } from "~/components/common/Modal";
import { getOrders } from "~/lib/api/queries";
import { receiptUrl } from "~/lib/api/api";
import { useI18n } from "~/lib/i18n";
import { errorMessage, notify } from "~/lib/toast";
import type { Order } from "~/lib/types";
import { capitalize } from "~/lib/utils";

const listBadge: Record<string, string> = {
  Completed: "badge-success",
  Delivered: "badge-success",
  Processing: "badge-info",
  Failed: "badge-error",
  Cancelled: "badge-warning",
};
const modalBadge: Record<string, string> = {
  Completed: "badge-success",
  Pending: "badge-warning",
  Failed: "badge-error",
};
const VIEWABLE = ["Completed", "Processing", "Pending"];

function Row(props: { label: string; children: JSX.Element }) {
  return (
    <div class="flex justify-between items-center">
      <span class="font-medium text-gray-600">{props.label}</span>
      {props.children}
    </div>
  );
}

/** The per-order <dialog> from billing_partial.html. */
function OrderDialog(props: { order: Order; onClose: () => void }) {
  const { t } = useI18n();
  const [opening, setOpening] = createSignal(false);

  // fetchAndOpenReceipt() in lib.js
  const openReceipt = async () => {
    setOpening(true);
    try {
      window.open(await receiptUrl(props.order.pid), "_blank", "noopener");
    } catch (err) {
      notify.error(errorMessage(err, t("studio-billing-receipt-failed")));
    } finally {
      setOpening(false);
    }
  };

  return (
    <Modal open onClose={props.onClose} boxClass="w-11/12 max-w-2xl" closeLabel={t("billing-modal-button-close")}>
      <h3 class="text-lg font-bold mb-4">{t("billing-modal-title")}</h3>
      <div class="space-y-3">
        <Row label={t("billing-modal-label-order-id")}>
          <span class="font-mono text-sm">#{props.order.id}</span>
        </Row>
        <Row label={t("billing-modal-label-date")}>
          <span>{props.order.created_at}</span>
        </Row>
        <Row label={t("billing-modal-label-status")}>
          <span class={`badge ${modalBadge[props.order.status] ?? "badge-ghost"}`}>{props.order.status}</span>
        </Row>
        <div class="divider my-1" />
        <Row label={t("billing-modal-label-plan")}>
          <span>{capitalize(props.order.plan)}</span>
        </Row>
        <Row label={t("billing-modal-label-credits")}>
          <span>{t("studio-billing-credits", { count: props.order.credit_amount })}</span>
        </Row>
        <Show when={props.order.model_amount > 0}>
          <Row label={t("billing-modal-label-models")}>
            <span>{t("studio-billing-models", { count: props.order.model_amount })}</span>
          </Row>
        </Show>
        <div class="divider my-1" />
        <Row label={t("billing-modal-label-amount")}>
          <span class="font-semibold">${props.order.payment_amount}</span>
        </Row>
        <Row label={t("billing-modal-label-payment-id")}>
          <span class="font-mono text-xs" title={props.order.pid}>
            {props.order.pid.length > 20 ? `${props.order.pid.slice(0, 17)}...` : props.order.pid}
          </span>
        </Row>
      </div>
      <div class="modal-action mt-6">
        <Show when={props.order.status === "Completed"}>
          <button type="button" disabled={opening()} onClick={openReceipt} class="btn btn-primary btn-sm">
            {t("billing-modal-button-view-receipt")}
          </button>
        </Show>
      </div>
    </Modal>
  );
}

/** /studio/billing (billing_partial.html). */
export default function BillingPage() {
  const { t } = useI18n();
  const orders = createAsync(() => getOrders());
  const [selected, setSelected] = createSignal<Order | null>(null);

  return (
    <div class="container mx-auto px-4 py-8 max-w-7xl">
      <Title>{t("billing-script-page-title")}</Title>
      <div class="mb-8 flex flex-col justify-center items-center">
        <h1 class="text-3xl font-bold text-base-content">{t("billing-page-title")}</h1>
        <p class="text-base-content/70 mt-2">{t("billing-page-subtitle")}</p>
      </div>

      <div class="space-y-6">
        <For
          each={orders()}
          fallback={
            <div class="text-center text-base-content/60 p-10 bg-base-100 rounded-lg border border-base-300/50">
              {t("billing-empty-state")}
            </div>
          }
        >
          {(order) => (
            <div class="bg-base-100 rounded-lg shadow-sm border border-base-300/50">
              <div class="p-4 sm:p-6 flex flex-col sm:flex-row justify-between items-start sm:items-center gap-4">
                <div class="mb-4 sm:mb-0">
                  <div class="flex flex-wrap items-center gap-x-4 gap-y-1">
                    <span class="text-sm font-medium text-base-content">{t("studio-billing-order", { id: String(order.id) })}</span>
                    <div class={`badge badge-sm sm:badge-md ${listBadge[order.status] ?? "badge-neutral"}`}>{order.status}</div>
                  </div>
                  <p class="text-xs sm:text-sm text-base-content/60 mt-1">
                    {t("studio-billing-order-date", { date: order.created_at })}
                  </p>
                </div>

                <div class="flex flex-col items-start sm:flex-row sm:items-center sm:justify-end gap-2 sm:gap-4 w-full sm:w-auto">
                  <p class="text-lg font-semibold text-base-content text-left sm:text-right w-full sm:w-auto">
                    ${order.payment_amount}
                  </p>
                  <Show when={VIEWABLE.includes(order.status)}>
                    <button type="button" class="btn btn-primary btn-sm" onClick={() => setSelected(order)}>
                      {t("billing-button-view-order")}
                    </button>
                  </Show>
                </div>
              </div>
            </div>
          )}
        </For>
      </div>

      <Show when={selected()} keyed>
        {(order) => <OrderDialog order={order} onClose={() => setSelected(null)} />}
      </Show>
    </div>
  );
}
