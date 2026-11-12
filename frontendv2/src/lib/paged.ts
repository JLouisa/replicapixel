import { createEffect, createMemo, createSignal, on, type Accessor } from "solid-js";
import type { Page } from "~/lib/types";

/**
 * A first page from a router query plus client-loaded follow-up pages, with
 * local updates. Replaces the htmx infinite scroll (`hx-trigger="intersect
 * once" hx-swap="afterend"`) and the per-card outerHTML swaps.
 *
 * Pagination uses the server's `next_cursor`, so there is no guessing from
 * page sizes.
 */
export function createPagedList<T>(options: {
  first: Accessor<Page<T> | undefined>;
  key: (item: T) => string;
  loadAfter: (cursor: string) => Promise<Page<T>>;
}) {
  const [added, setAdded] = createSignal<T[]>([]);
  const [extra, setExtra] = createSignal<T[]>([]);
  const [patches, setPatches] = createSignal<Record<string, T | null>>({});
  const [cursor, setCursor] = createSignal<string | null | undefined>(undefined);
  const [loading, setLoading] = createSignal(false);

  // A refetch of the first page (after revalidate) starts the list over.
  createEffect(
    on(
      options.first,
      () => {
        setAdded([]);
        setExtra([]);
        setPatches({});
        setCursor(undefined);
      },
      { defer: true },
    ),
  );

  const items = createMemo(() => {
    const p = patches();
    const seen = new Set<string>();
    const out: T[] = [];
    for (const item of [...added(), ...(options.first()?.items ?? []), ...extra()]) {
      const k = options.key(item);
      if (seen.has(k)) continue;
      seen.add(k);
      if (!(k in p)) out.push(item);
      else if (p[k]) out.push(p[k] as T);
    }
    return out;
  });

  /** The cursor for the next page: from the last loaded page, else the first page. */
  const nextCursor = () => {
    const c = cursor();
    return c === undefined ? (options.first()?.next_cursor ?? null) : c;
  };

  const loadMore = async () => {
    const after = nextCursor();
    if (loading() || !after) return;
    setLoading(true);
    try {
      const page = await options.loadAfter(after);
      setExtra((prev) => [...prev, ...page.items]);
      setCursor(page.next_cursor);
    } catch (err) {
      console.error("Loading more failed", err);
      setCursor(null);
    } finally {
      setLoading(false);
    }
  };

  return {
    items,
    hasMore: () => !!nextCursor(),
    loading,
    loadMore,
    /** Show freshly created items at the top (generation responses). */
    prepend: (newItems: T[]) => setAdded((prev) => [...newItems, ...prev]),
    update: (item: T) => setPatches((p) => ({ ...p, [options.key(item)]: item })),
    remove: (key: string) => setPatches((p) => ({ ...p, [key]: null })),
  };
}
