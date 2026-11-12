import { onCleanup, onMount, type Accessor } from "solid-js";

/**
 * Polls the status of every in-progress item in a list with ONE request per
 * tick. Replaces per-card htmx polling (`hx-trigger="every 2s"` on each image),
 * which sent one request per generating item: 20 images meant 10 requests per
 * second per user.
 *
 * Ticks without pending items send nothing.
 */
export function useStatusPolling<T, K extends string | number>(options: {
  items: Accessor<T[]>;
  key: (item: T) => K;
  isPending: (item: T) => boolean;
  /** Status of several items in one call. */
  fetch: (keys: K[]) => Promise<T[]>;
  /** Called for each item whose state changed. */
  onUpdate: (item: T) => void;
  /** Compares old and new; defaults to JSON equality. */
  changed?: (before: T, after: T) => boolean;
  intervalMs: number;
}) {
  const changed = options.changed ?? ((a: T, b: T) => JSON.stringify(a) !== JSON.stringify(b));

  onMount(() => {
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;

    const tick = async () => {
      const pending = options.items().filter(options.isPending);
      if (pending.length > 0) {
        try {
          const latest = await options.fetch(pending.map(options.key));
          const byKey = new Map(pending.map((p) => [options.key(p), p]));
          for (const item of latest) {
            const before = byKey.get(options.key(item));
            if (before && changed(before, item)) options.onUpdate(item);
          }
        } catch (err) {
          console.error("Status polling failed", err);
        }
      }
      if (!stopped) timer = setTimeout(tick, options.intervalMs);
    };

    timer = setTimeout(tick, options.intervalMs);
    onCleanup(() => {
      stopped = true;
      clearTimeout(timer);
    });
  });
}
