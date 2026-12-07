// Pages that the Rust server still renders. Everything under /studio is this app.
const base = (import.meta.env.VITE_BACKEND_PUBLIC_URL ?? "").replace(/\/$/, "");

export const backendHref = (path: string) => `${base}${path}`;

export const links = {
  home: () => backendHref("/"),
  pricing: () => backendHref("/#pricing"),
  login: () => backendHref("/login"),
  support: () => backendHref("/support"),
};

/** Dashboard routes. Same URLs the Tera dashboard used (`/studio/...`). */
export const studio = {
  root: "/studio",
  models: "/studio/models",
  createModel: "/studio/models/create",
  packs: "/studio/packs",
  photo: "/studio/photo",
  favorite: "/studio/album/favorite",
  deleted: "/studio/album/deleted",
  video: "/studio/video",
  features: "/studio/features",
  billing: "/studio/billing",
  settings: "/studio/settings",
} as const;
