import { createAsync, revalidate, type RouteSectionProps } from "@solidjs/router";
import { createEffect, ErrorBoundary, Show, Suspense } from "solid-js";
import { Navbar, NavbarSkeleton } from "~/components/layout/Navbar";
import { Sidebar } from "~/components/layout/Sidebar";
import { getConfig, getSession } from "~/lib/api/queries";
import { useI18n } from "~/lib/i18n";
import { adoptAccountTheme } from "~/lib/theme";
import { errorMessage } from "~/lib/toast";

/**
 * Dashboard shell for every /studio/* page (dashboard_base_extend.html).
 * The old `#dashboard_content` htmx swap target is the <main> below: child
 * routes render into it on client-side navigation. A 401 from any request
 * sends the browser to /login (see lib/api/http.ts).
 */
export default function StudioLayout(props: RouteSectionProps) {
  const { t } = useI18n();
  const session = createAsync(() => getSession());
  const config = createAsync(() => getConfig());

  // First visit on this browser: use the theme saved on the account.
  createEffect(() => {
    const theme = session()?.settings.theme;
    if (theme) adoptAccountTheme(theme);
  });

  return (
    <div class="w-screen h-screen flex flex-col overflow-hidden">
      <div class="bg-base">
        <Suspense fallback={<NavbarSkeleton />}>
          <Show when={session()} fallback={<NavbarSkeleton />}>
            {(s) => <Navbar session={s()} websiteName={config()?.website_name ?? "ReplicaPixel"} />}
          </Show>
        </Suspense>
      </div>

      <div class="flex flex-1 overflow-hidden">
        <Sidebar />
        <main id="dashboard_content" class="flex-1 bg-base-300 overflow-y-auto p-4">
          <ErrorBoundary
            fallback={(err, reset) => (
              <div role="alert" class="alert alert-error max-w-xl mx-auto mt-20">
                <span>{errorMessage(err, t("studio-error-page"))}</span>
                <button
                  type="button"
                  class="btn btn-sm"
                  onClick={async () => {
                    await revalidate();
                    reset();
                  }}
                >
                  {t("studio-retry")}
                </button>
              </div>
            )}
          >
            <Suspense
              fallback={
                <div class="flex justify-center py-20">
                  <span class="loading loading-spinner loading-lg" />
                </div>
              }
            >
              {props.children}
            </Suspense>
          </ErrorBoundary>
        </main>
      </div>
    </div>
  );
}
