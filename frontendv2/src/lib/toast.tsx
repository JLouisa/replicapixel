import { createSignal, Show } from "solid-js";

// Replaces the Alpine `toast` store from frontend/index.ts. The old store kept
// separate isError/isWarn flags that were never reset (a warning after an
// error stayed red). A single `kind` fixes that.
type Kind = "success" | "warn" | "error";
const [toast, setToast] = createSignal<{ message: string; kind: Kind } | null>(null);
let timer: ReturnType<typeof setTimeout> | undefined;

function show(kind: Kind, message: string, duration = 5000) {
  clearTimeout(timer);
  setToast({ message, kind });
  timer = setTimeout(() => setToast(null), duration);
}

export const notify = {
  success: (message: string, duration?: number) => show("success", message, duration),
  warn: (message: string, duration?: number) => show("warn", message, duration),
  error: (message: string, duration?: number) => show("error", message, duration),
};

/** Message of an unknown thrown value. */
export const errorMessage = (err: unknown, fallback = "An unexpected error occurred. Please try again.") =>
  err instanceof Error && err.message ? err.message : typeof err === "string" ? err : fallback;

const colors: Record<Kind, string> = {
  success: "bg-green-700",
  warn: "bg-orange-500",
  error: "bg-red-500",
};

export function Toaster() {
  return (
    <Show when={toast()}>
      {(t) => (
        <div
          role="status"
          class={`fixed bottom-5 right-5 px-4 py-2 rounded shadow-lg text-white z-30 ${colors[t().kind]}`}
        >
          <span>{t().message}</span>
        </div>
      )}
    </Show>
  );
}
