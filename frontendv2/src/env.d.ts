/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** "true" = in-browser mock data instead of the Rust API. */
  readonly VITE_USE_MOCKS?: string;
  /** Origin of the Rust API. Empty = same origin (reverse proxy / dev proxy). */
  readonly VITE_API_URL?: string;
  /** Prefix for links to pages the Rust server renders. Empty = same origin. */
  readonly VITE_BACKEND_PUBLIC_URL?: string;
}
