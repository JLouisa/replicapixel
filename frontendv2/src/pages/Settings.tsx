import { Title } from "@solidjs/meta";
import { createAsync } from "@solidjs/router";
import { createSignal, Show, type JSX } from "solid-js";
import { LanguageMenu } from "~/components/common/LanguageMenu";
import { Modal } from "~/components/common/Modal";
import { Icon, type IconName } from "~/components/icons/Icon";
import { changePassword, deleteAccount, setSetting } from "~/lib/api/api";
import { getConfig, getSession } from "~/lib/api/queries";
import { useI18n } from "~/lib/i18n";
import { backendHref, links } from "~/lib/links";
import { setTheme, theme } from "~/lib/theme";
import { errorMessage, notify } from "~/lib/toast";
import type { Session } from "~/lib/types";

function SwitchRow(props: {
  id: string;
  icon: IconName;
  label: string;
  description: string;
  checked: boolean;
  busy?: boolean;
  onToggle: () => void;
}) {
  return (
    <div class="flex items-center justify-between py-3">
      <div class="flex items-center gap-4">
        <span class="text-primary">
          <Icon name={props.icon} />
        </span>
        <div>
          <label for={props.id} class="font-medium cursor-pointer">
            {props.label}
          </label>
          <p class="text-sm text-base-content/60">{props.description}</p>
        </div>
      </div>
      <div class="flex items-center">
        <Show when={props.busy}>
          <span class="loading loading-spinner loading-sm mr-2" />
        </Show>
        <input
          type="checkbox"
          id={props.id}
          class="toggle toggle-primary"
          checked={props.checked}
          disabled={props.busy}
          onChange={(e) => {
            e.currentTarget.checked = props.checked; // follow state, not the click
            props.onToggle();
          }}
        />
      </div>
    </div>
  );
}

/** Email / marketing switches (partials/email_notification.html, marketing_notification.html). */
function EmailSettingRow(props: {
  id: string;
  icon: IconName;
  label: string;
  description: string;
  kind: "email" | "marketing";
  initial: boolean;
}) {
  const { t } = useI18n();
  const [checked, setChecked] = createSignal(props.initial);
  const [busy, setBusy] = createSignal(false);

  const toggle = async () => {
    const next = !checked();
    setBusy(true);
    try {
      await setSetting(props.kind, next);
      setChecked(next);
    } catch (err) {
      notify.error(errorMessage(err, t("studio-error-generic")));
    } finally {
      setBusy(false);
    }
  };

  return <SwitchRow {...props} checked={checked()} busy={busy()} onToggle={toggle} />;
}

const passwordInput =
  "appearance-none border pl-12 border-gray-100 shadow-sm focus:shadow-md focus:placeholder-gray-600 transition w-full rounded-md py-3 text-gray-600 leading-tight focus:outline-none focus:ring-gray-600";

/** partials/password_settings_partial.html, only for email/password accounts. */
function PasswordCard() {
  const { t } = useI18n();
  const [message, setMessage] = createSignal<string | null>(null);
  const [submitting, setSubmitting] = createSignal(false);

  const submit = async (e: SubmitEvent) => {
    e.preventDefault();
    const form = e.currentTarget as HTMLFormElement;
    const data = new FormData(form);
    const body = {
      current_password: String(data.get("current_password") ?? ""),
      password: String(data.get("password") ?? ""),
      confirm_password: String(data.get("confirm_password") ?? ""),
    };
    if (body.password !== body.confirm_password) return setMessage(t("studio-settings-password-mismatch"));
    setSubmitting(true);
    setMessage(null);
    try {
      const error = await changePassword(body);
      if (error) setMessage(error);
      else {
        form.reset();
        notify.success(t("studio-settings-password-changed"));
      }
    } catch (err) {
      setMessage(errorMessage(err, t("studio-error-generic")));
    } finally {
      setSubmitting(false);
    }
  };

  const field = (name: string, placeholder: string, autocomplete: string): JSX.Element => (
    <div class="relative">
      <input
        class={passwordInput}
        id={name}
        name={name}
        type="password"
        required
        autocomplete={autocomplete}
        placeholder={placeholder}
        aria-label={placeholder}
      />
      <div class="absolute left-0 inset-y-0 flex items-center">
        <Icon name="lock" />
      </div>
    </div>
  );

  return (
    <form class="card bg-base-100 shadow mb-6" onSubmit={submit}>
      <div class="card-body">
        <h2 class="text-lg font-medium mb-4">{t("settings-password-title")}</h2>
        <div class="grid gap-4">
          {field("current_password", t("studio-settings-password-current"), "current-password")}
          {field("password", t("studio-settings-password-new"), "new-password")}
          {field("confirm_password", t("studio-settings-password-confirm"), "new-password")}
          <p class="text-red-600 min-h-6" role="alert">
            {message()}
          </p>
          <button type="submit" disabled={submitting()} class="btn btn-primary">
            {t("settings-password-button-change")}
          </button>
        </div>
      </div>
    </form>
  );
}

/**
 * The three-step delete confirmation (the delete_account_* dialogs). The Tera
 * version's final step only closed the dialog; this one calls
 * DELETE /api/v2/account, which anonymizes the user and purges their content.
 */
function DeleteAccount(props: { email: string }) {
  const { t } = useI18n();
  const [step, setStep] = createSignal(0);
  const [typed, setTyped] = createSignal("");
  const [deleting, setDeleting] = createSignal(false);
  const matches = () => typed().trim().toLowerCase() === props.email.trim().toLowerCase();

  const close = () => {
    if (deleting()) return;
    setStep(0);
    setTyped("");
  };

  const confirmDelete = async () => {
    if (!matches()) return;
    setDeleting(true);
    try {
      await deleteAccount(typed().trim());
      notify.success(t("studio-settings-account-deleted"));
      window.location.assign(links.home());
    } catch (err) {
      notify.error(errorMessage(err, t("studio-error-generic")));
      setDeleting(false);
    }
  };

  const actions = (confirmLabel: string, onConfirm: () => void, disabled = false) => (
    <div class="modal-action justify-between">
      <button type="button" class="btn" onClick={close} disabled={deleting()}>
        {t("settings-modal-button-cancel")}
      </button>
      <button type="button" class="btn btn-error btn-outline" disabled={disabled} onClick={onConfirm}>
        <Show when={deleting()}>
          <span class="loading loading-spinner loading-sm" />
        </Show>
        {confirmLabel}
      </button>
    </div>
  );

  return (
    <>
      <div class="card bg-base-100 shadow">
        <div class="card-body">
          <h2 class="text-lg font-medium text-error mb-2">{t("settings-delete-title")}</h2>
          <p class="text-sm text-base-content/60 mb-4">{t("settings-delete-description")}</p>
          <button type="button" class="btn btn-error btn-outline" onClick={() => setStep(1)}>
            {t("settings-delete-button")}
          </button>
        </div>
      </div>

      <Modal open={step() === 1} onClose={() => step() === 1 && close()} class="modal-bottom sm:modal-middle" closeLabel={t("settings-modal-button-close")}>
        <h3 class="text-lg font-bold text-error">{t("settings-delete-modal1-title")}</h3>
        <p class="py-4">{t("settings-delete-modal1-text")}</p>
        {actions(t("settings-delete-modal1-button-confirm"), () => setStep(2))}
      </Modal>

      <Modal open={step() === 2} onClose={() => step() === 2 && close()} class="modal-bottom sm:modal-middle" closeLabel={t("settings-modal-button-close")}>
        <h3 class="text-lg font-bold text-error">{t("settings-delete-modal2-title")}</h3>
        <div class="py-4 space-y-2">
          <p>{t("settings-delete-modal2-intro")}</p>
          <ul class="list-disc list-inside text-base-content/80 ml-4">
            <li>{t("settings-delete-modal2-consequence1")}</li>
            <li>{t("settings-delete-modal2-consequence2")}</li>
            <li>{t("settings-delete-modal2-consequence3")}</li>
          </ul>
          <p>{t("settings-delete-modal2-intro-additionally")}</p>
          <ul class="list-disc list-inside text-base-content/80 ml-4">
            <li>{t("settings-delete-modal2-consequence4")}</li>
            <li>{t("settings-delete-modal2-consequence5")}</li>
          </ul>
          <p class="font-semibold mt-2">{t("settings-delete-modal2-warning")}</p>
        </div>
        {actions(t("settings-delete-modal2-button-confirm"), () => setStep(3))}
      </Modal>

      <Modal open={step() === 3} onClose={() => step() === 3 && close()} class="modal-bottom sm:modal-middle" closeLabel={t("settings-modal-button-close")}>
        <h3 class="text-lg font-bold text-error">{t("settings-delete-modal3-title")}</h3>
        <p>{t("settings-delete-modal3-instruction")}</p>
        <p class="py-2 text-red-600 font-bold">"{props.email}"</p>
        <input
          type="email"
          value={typed()}
          onInput={(e) => setTyped(e.currentTarget.value)}
          placeholder={t("settings-delete-modal3-placeholder")}
          aria-label={t("settings-delete-modal3-placeholder")}
          class="input input-bordered w-full my-4"
          disabled={deleting()}
        />
        <p class="text-sm text-warning mb-4 font-semibold">{t("settings-delete-modal3-final-warning")}</p>
        {actions(t("settings-delete-modal3-button-confirm"), confirmDelete, !matches() || deleting())}
      </Modal>
    </>
  );
}

function PolicyLink(props: { href: string; icon: IconName; title: string; description: string }) {
  return (
    <a href={props.href} target="_blank" class="block">
      <div class="flex items-center gap-3 p-4 bg-base-200 rounded-lg">
        <Icon name={props.icon} />
        <div>
          <h2 class="font-medium">{props.title}</h2>
          <p class="text-sm text-base-content/70">{props.description}</p>
        </div>
      </div>
    </a>
  );
}

function SettingsContent(props: { session: Session; privacy: string; terms: string }) {
  const { t } = useI18n();
  const user = () => props.session.user;
  const settings = () => props.session.settings;

  return (
    <div class="min-h-screen p-4 md:p-8">
      <div class="max-w-3xl mx-auto">
        <div class="mb-8">
          <h1 class="text-2xl font-semibold">{t("settings-header-title")}</h1>
          <p class="text-base-content/60">{t("settings-header-subtitle")}</p>
        </div>

        <div class="card bg-base-100 shadow mb-6">
          <div class="card-body">
            <h2 class="text-lg font-medium mb-4">{t("settings-profile-title")}</h2>
            <div class="flex items-center gap-2 mb-6">
              <div class="flex items-center justify-center bg-neutral text-neutral-content w-24 h-24 rounded-full">
                <span class="text-2xl font-medium">{user().name.trim().charAt(0).toUpperCase()}</span>
              </div>
            </div>
            <dl class="divide-y divide-base-200 pt-4">
              <div class="py-3 sm:grid sm:grid-cols-3 sm:gap-4">
                <dt class="text-sm font-medium text-base-content/70">{t("settings-profile-label-name")}</dt>
                <dd class="mt-1 text-base text-base-content sm:col-span-2 sm:mt-0 font-semibold">{user().name}</dd>
              </div>
              <div class="py-3 sm:grid sm:grid-cols-3 sm:gap-4">
                <dt class="text-sm font-medium text-base-content/70">{t("settings-profile-label-email")}</dt>
                <dd class="mt-1 text-base text-base-content sm:col-span-2 sm:mt-0 font-semibold">{user().email}</dd>
              </div>
            </dl>
          </div>
        </div>

        <Show when={user().account === "website"}>
          <PasswordCard />
        </Show>

        <div class="card bg-base-100 shadow mb-6">
          <div class="card-body">
            <h2 class="text-lg font-medium mb-4">{t("settings-general-title")}</h2>
            <div class="p-6 space-y-6">
              <EmailSettingRow
                id="email_notifications_toggle"
                icon="mail"
                kind="email"
                initial={settings().enable_notification_email}
                label={t("settings-email-notifications-label")}
                description={t("settings-email-notifications-description")}
              />
              <EmailSettingRow
                id="marketing_notifications_toggle"
                icon="bell"
                kind="marketing"
                initial={settings().enable_marketing_email}
                label={t("settings-marketing-emails-label")}
                description={t("settings-marketing-emails-description")}
              />
              {/* Same setting as the navbar sun/moon toggle (lib/theme.ts). */}
              <SwitchRow
                id="dark_mode_toggle"
                icon="moon"
                checked={theme() === "dark"}
                label={t("settings-dark-mode-label")}
                description={t("settings-dark-mode-description")}
                onToggle={() => void setTheme(theme() === "dark" ? "light" : "dark")}
              />

              <div class="flex items-center justify-between py-3">
                <div class="flex items-center gap-4">
                  <span class="text-primary">
                    <Icon name="globe" />
                  </span>
                  <div>
                    <h2 class="font-medium">{t("studio-settings-language")}</h2>
                    <p class="text-sm text-base-content/70">{t("studio-settings-language-desc")}</p>
                  </div>
                </div>
                <LanguageMenu />
              </div>

              <PolicyLink
                href={links.support()}
                icon="mail"
                title={t("studio-support")}
                description={t("studio-support-desc")}
              />
              <PolicyLink
                href={props.privacy}
                icon="shieldCheck"
                title={t("settings-privacy-policy-title")}
                description={t("settings-privacy-policy-desc")}
              />
              <PolicyLink
                href={props.terms}
                icon="shieldUser"
                title={t("settings-terms-policy-title")}
                description={t("settings-terms-policy-desc")}
              />
            </div>
          </div>
        </div>

        <DeleteAccount email={user().email} />
      </div>
    </div>
  );
}

/** /studio/settings (settings_partial.html). */
export default function SettingsPage() {
  const { t } = useI18n();
  const session = createAsync(() => getSession());
  const config = createAsync(() => getConfig());

  return (
    <>
      <Title>{t("settings-page-title")}</Title>
      <Show when={session()}>
        {(s) => (
          <SettingsContent
            session={s()}
            privacy={backendHref(config()?.policy.privacy ?? "/policy/privacy")}
            terms={backendHref(config()?.policy.terms ?? "/policy/terms-and-conditions")}
          />
        )}
      </Show>
    </>
  );
}
