import { onMount, Show } from "solid-js";
import { observeOnce } from "~/lib/utils";

/** Invisible marker; calls `onVisible` once when it scrolls into view. */
function Sentinel(props: { onVisible: () => void }) {
  let el!: HTMLDivElement;
  onMount(() => observeOnce(el, props.onVisible));
  return <div ref={el} class="h-px w-full" />;
}

/**
 * Infinite-scroll trigger placed after a list. It is keyed on the item count,
 * so a fresh marker appears after every page (htmx used `intersect once` on
 * the last card of each batch).
 */
export function LoadMore(props: { count: number; hasMore: boolean; loading: boolean; onLoad: () => void }) {
  return (
    <>
      <Show when={props.hasMore && !props.loading && props.count} keyed>
        <Sentinel onVisible={props.onLoad} />
      </Show>
      <Show when={props.loading}>
        <div class="flex justify-center py-4 w-full">
          <span class="loading loading-spinner" />
        </div>
      </Show>
    </>
  );
}
