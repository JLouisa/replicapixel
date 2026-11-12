import { Title } from "@solidjs/meta";
import { A } from "@solidjs/router";
import { useI18n } from "~/lib/i18n";
import { studio } from "~/lib/links";

export default function NotFound() {
  const { t } = useI18n();
  return (
    <main class="min-h-screen flex flex-col items-center justify-center gap-4">
      <Title>404</Title>
      <h1 class="text-4xl font-bold">404</h1>
      <p class="text-base-content/70">{t("studio-not-found")}</p>
      <A href={studio.photo} class="btn btn-primary">
        {t("studio-back-to-studio")}
      </A>
    </main>
  );
}
