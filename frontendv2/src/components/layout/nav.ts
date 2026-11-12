import type { IconName } from "~/components/icons/Icon";
import { studio } from "~/lib/links";

/** Sidebar / mobile menu entries, in the order of dashboard_sidebar.html. */
export const NAV_ITEMS: { href: string; icon: IconName; label: string }[] = [
  { href: studio.models, icon: "faces", label: "sidebar-tooltip-replicas" },
  { href: studio.packs, icon: "pack", label: "sidebar-tooltip-packs" },
  { href: studio.photo, icon: "album", label: "sidebar-tooltip-album" },
  { href: studio.favorite, icon: "bookmark", label: "sidebar-tooltip-favorite" },
  { href: studio.deleted, icon: "trash", label: "sidebar-tooltip-deleted" },
  { href: studio.video, icon: "video", label: "sidebar-tooltip-video" },
  { href: studio.features, icon: "feedback", label: "sidebar-tooltip-features" },
  { href: studio.billing, icon: "orderHistory", label: "sidebar-tooltip-order-history" },
  { href: studio.settings, icon: "settings", label: "sidebar-tooltip-settings" },
];
