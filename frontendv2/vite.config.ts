import { realpathSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig, loadEnv } from "vite";
import solid from "vite-plugin-solid";
import tailwindcss from "@tailwindcss/vite";

// Windows: a terminal opened as "f:\dev" (lowercase drive, e.g. VS Code) makes
// these paths start with "f:" while Vite resolves modules as "F:", and the
// relative import it computes between the two breaks. Normalise the drive letter.
const dir = (relative: string) =>
  realpathSync
    .native(fileURLToPath(new URL(relative, import.meta.url)))
    .replace(/^[a-z]:/, (drive) => drive.toUpperCase());

const root = dir(".");
const src = dir("./src");
// Translations stay in the Rust project (assets/i18n) so the Tera pages that are
// not migrated yet and this app share one source of truth.
const i18nDir = dir("../assets/i18n");

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, root, "");
  const backend = env.BACKEND_URL || "http://localhost:5150";

  return {
    root,
    // The SPA lives under /studio/, the URLs the Tera dashboard used. Everything
    // else on the domain (home, login, payment, policies, /api, /static) is the
    // Rust server.
    base: "/studio/",
    plugins: [solid(), tailwindcss()],
    resolve: {
      alias: { "~": src, "@i18n": i18nDir },
    },
    server: {
      port: 3000,
      fs: { allow: [root, i18nDir] },
      // Dev: one origin like production. Every path outside /studio goes to the
      // Rust server, so the `auth` cookie, /api calls and links to "/", "/login"
      // or "/#pricing" all work from localhost:3000.
      proxy: {
        "^/(?!studio(/|$)).*": { target: backend, changeOrigin: false },
      },
    },
    build: {
      target: "es2022",
    },
  };
});
