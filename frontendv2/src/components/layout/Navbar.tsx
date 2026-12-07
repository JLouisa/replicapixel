import { BuyCreditsButton } from "~/components/common/BuyCreditsButton";
import { DarkModeToggle } from "~/components/common/DarkModeToggle";
import { Icon } from "~/components/icons/Icon";
import { logout } from "~/lib/api/api";
import { useI18n } from "~/lib/i18n";
import { links } from "~/lib/links";
import type { Session } from "~/lib/types";
import { MobileMenu } from "./MobileMenu";

function CreditCounters(props: { session: Session }) {
  const { t } = useI18n();
  return (
    <>
      <div class="inline-flex items-center select-none" title={t("studio-credits-replicas")}>
        <Icon name="model" />
        <span class="ml-1">{props.session.credits.model_amount}</span>
      </div>
      <div class="inline-flex items-center select-none" title={t("studio-credits-images")}>
        <Icon name="credit" />
        <span class="ml-1">{props.session.credits.credit_amount}</span>
      </div>
    </>
  );
}

/** First letter of the name, upper-cased (`user.name | truncate(length=1) | upper`). */
const initial = (name: string) => name.trim().charAt(0).toUpperCase();

/**
 * Top bar (navbar.html + navbar_user_partial.html). The search box was
 * removed: it was never wired to anything.
 */
export function Navbar(props: { session: Session; websiteName: string }) {
  const { t } = useI18n();

  return (
    <nav class="flex items-center justify-between px-4 py-2 md:shadow-lg relative z-20">
      {/* Desktop */}
      <div class="hidden sm:flex w-full items-center justify-between">
        <div class="flex items-center flex-shrink-0">
          <a class="h-6 w-6 mr-2 sm:mr-0 mx-auto" href={links.home()} rel="external" aria-label="Home">
            <Icon name="logo" />
          </a>
          <a href={links.home()} rel="external">
            <div class="hidden sm:block text-lg font-bold ml-4 cursor-pointer select-none">{props.websiteName}</div>
          </a>
        </div>

        <div class="flex items-center space-x-4">
          <DarkModeToggle />
          <BuyCreditsButton compact />
          <CreditCounters session={props.session} />
          <div class="relative hover-menu">
            <div class="flex items-center hover:bg-base-100 rounded-full p-1 cursor-pointer">
              <div class="flex items-center justify-center bg-neutral text-neutral-content w-8 h-8 rounded-full select-none">
                <span class="text-sm font-medium">{initial(props.session.user.name)}</span>
              </div>
            </div>
            <ul class="hover-menu-panel transition duration-300 md:absolute top-full right-0 md:w-48 md:shadow-lg md:rounded-b bg-base-100 z-20">
              <li>
                <a href={links.support()} rel="external" class="flex w-full px-4 py-3 hover:bg-base-300">
                  {t("studio-support")}
                </a>
              </li>
              <li>
                <button
                  type="button"
                  onClick={() => void logout()}
                  class="flex w-full text-left px-4 py-3 hover:bg-base-300 cursor-pointer"
                >
                  {t("navbar-logout")}
                </button>
              </li>
            </ul>
          </div>
        </div>
      </div>

      {/* Mobile */}
      <div class="w-full sm:hidden flex items-center justify-between overflow-hidden">
        <a class="h-6 w-6" href={links.home()} rel="external" aria-label="Home">
          <Icon name="logo2" />
        </a>
        <BuyCreditsButton compact />
        <CreditCounters session={props.session} />
        <MobileMenu />
      </div>
    </nav>
  );
}

/** Placeholder bar while the session loads. */
export function NavbarSkeleton() {
  return (
    <div class="h-14 px-4 py-2 md:shadow-lg flex items-center">
      <div class="skeleton h-6 w-6 rounded-full" />
      <div class="skeleton h-4 w-28 ml-4" />
    </div>
  );
}
