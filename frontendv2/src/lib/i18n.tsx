import { FluentBundle, FluentResource, type FluentVariable } from "@fluent/bundle";
import { createContext, createMemo, useContext, type Accessor, type ParentProps } from "solid-js";
import type { Lang } from "~/lib/types";

// The .ftl files stay in the Rust project (assets/i18n, aliased as @i18n in
// vite.config.ts) and are bundled at build time:
//   shared.ftl + <lang>/dashboard.ftl  the keys the Tera dashboard used
//   <lang>/studio.ftl                  strings added for this app
const sources = import.meta.glob<string>(
  ["@i18n/shared.ftl", "@i18n/*/dashboard.ftl", "@i18n/*/studio.ftl"],
  { query: "?raw", import: "default", eager: true },
);

const shared = Object.entries(sources).find(([path]) => path.endsWith("/shared.ftl"))?.[1] ?? "";

function buildBundle(lang: Lang): FluentBundle {
  const bundle = new FluentBundle(lang, { useIsolating: false });
  bundle.addResource(new FluentResource(shared));
  for (const [path, text] of Object.entries(sources)) {
    if (path.includes(`/${lang}/`)) bundle.addResource(new FluentResource(text));
  }
  return bundle;
}

const bundles = new Map<Lang, FluentBundle>();
const bundleFor = (lang: Lang) => {
  let bundle = bundles.get(lang);
  if (!bundle) bundles.set(lang, (bundle = buildBundle(lang)));
  return bundle;
};

type Args = Record<string, FluentVariable>;

function format(bundle: FluentBundle, key: string, args?: Args): string | undefined {
  const message = bundle.getMessage(key);
  return message?.value ? bundle.formatPattern(message.value, args) : undefined;
}

/** `t("studio-dropzone-missing", { count: 3 })` fills `{ $count }`. */
export type Translate = (key: string, args?: Args) => string;

const I18nContext = createContext<{ lang: Accessor<Lang>; t: Translate }>();

export function I18nProvider(props: ParentProps<{ lang: Lang }>) {
  const lang = () => props.lang;
  const bundle = createMemo(() => bundleFor(lang()));
  // Missing keys fall back to English, then to the key itself (like fluent-templates).
  const t: Translate = (key, args) =>
    format(bundle(), key, args) ?? format(bundleFor("en-US"), key, args) ?? key;
  return <I18nContext.Provider value={{ lang, t }}>{props.children}</I18nContext.Provider>;
}

export function useI18n() {
  const ctx = useContext(I18nContext);
  if (!ctx) throw new Error("useI18n must be used inside <I18nProvider>");
  return ctx;
}

const LANGS: Lang[] = ["en-US", "es-ES", "de-DE", "nl-NL", "it-IT"];

/** Same lookup order as the backend i18n middleware: `lang` cookie, then the browser languages. */
export function detectLanguage(): Lang {
  const cookieLang = document.cookie
    .split(/;\s*/)
    .find((c) => c.startsWith("lang="))
    ?.slice(5);
  if (cookieLang && LANGS.includes(cookieLang as Lang)) return cookieLang as Lang;
  for (const accepted of navigator.languages ?? []) {
    const match = LANGS.find((l) => l === accepted || l.startsWith(`${accepted.slice(0, 2)}-`));
    if (match) return match;
  }
  return "en-US";
}

export const LANGUAGE_OPTIONS: { value: Lang; short: string; label: string }[] = [
  { value: "en-US", short: "EN", label: "🇺🇸 English" },
  { value: "es-ES", short: "ES", label: "🇪🇸 Español" },
  { value: "de-DE", short: "DE", label: "🇩🇪 Deutsch" },
  { value: "nl-NL", short: "NL", label: "🇳🇱 Dutch" },
  { value: "it-IT", short: "IT", label: "🇮🇹 Italian" },
];
