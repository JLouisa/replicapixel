import { svgs, type IconName } from "./svgs";

/**
 * Renders one of the icons copied from the old `partials/svg/*.html` includes.
 * The wrapper uses `display: contents`, so layout behaves as if the bare <svg>
 * were included in place, exactly like `{% include "partials/svg/x.html" %}`.
 */
export function Icon(props: { name: IconName }) {
  return <span class="icon" aria-hidden="true" innerHTML={svgs[props.name]} />;
}

export type { IconName };
