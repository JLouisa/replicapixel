import { createEffect, type JSX, type ParentProps } from "solid-js";

interface ModalProps {
  open: boolean;
  onClose: () => void;
  /** Extra classes on <dialog>, e.g. "modal-bottom sm:modal-middle". */
  class?: string;
  /** Extra classes on .modal-box. */
  boxClass?: string;
  closeLabel?: string;
  id?: string;
}

/**
 * daisyUI modal on a native <dialog>. Replaces the
 * `onclick="document.getElementById('…').showModal()"` pattern: the parent owns
 * an `open` signal instead of looking the dialog up by id.
 */
export function Modal(props: ParentProps<ModalProps>): JSX.Element {
  let dialog!: HTMLDialogElement;

  createEffect(() => {
    if (props.open && !dialog.open) dialog.showModal();
    if (!props.open && dialog.open) dialog.close();
  });

  return (
    <dialog id={props.id} ref={dialog} class={`modal ${props.class ?? ""}`} onClose={() => props.onClose()}>
      <div class={`modal-box ${props.boxClass ?? ""}`}>{props.children}</div>
      <form method="dialog" class="modal-backdrop">
        <button>{props.closeLabel ?? "close"}</button>
      </form>
    </dialog>
  );
}
