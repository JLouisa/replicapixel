import { Icon } from "~/components/icons/Icon";

/** "Nothing here yet" block with the ghost icon (several *_partial.html templates). */
export function EmptyState(props: { message: string; class?: string }) {
  return (
    <div class={`flex flex-col mx-auto items-center justify-center text-center ${props.class ?? ""}`}>
      <p class="text-gray-500 text-lg mb-4">{props.message}</p>
      <Icon name="ghost" />
    </div>
  );
}
