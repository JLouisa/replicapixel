import type { JSX } from "solid-js";
import { svgs, type IconName } from "./svgs";

/** The <svg> element of one of the icon strings. */
function toSvg(markup: string): Element {
  const template = document.createElement("template");
  template.innerHTML = markup.trim();
  const svg = template.content.firstElementChild!;
  svg.setAttribute("aria-hidden", "true");
  return svg;
}

/**
 * Renders one of the icons copied from the old `partials/svg/*.html` includes
 * as the bare <svg>, exactly like `{% include "partials/svg/x.html" %}`. No
 * wrapper element: daisyUI's `swap` (the navbar's sun/moon) finds its icons
 * with sibling selectors such as `input:checked ~ .swap-on`.
 */
export function Icon(props: { name: IconName }): JSX.Element {
  return <>{toSvg(svgs[props.name])}</>;
}

export type { IconName };
