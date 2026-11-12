import { Title } from "@solidjs/meta";
import { createAsync } from "@solidjs/router";
import { Show } from "solid-js";
import { CreateModelForm } from "~/components/models/CreateModelForm";
import { getConfig } from "~/lib/api/queries";
import { useI18n } from "~/lib/i18n";

/** /studio/models/create (extend_training_model_form.html). */
export default function CreateModelPage() {
  const { t } = useI18n();
  const config = createAsync(() => getConfig());

  return (
    <>
      <Title>{t("training-models-page-title")}</Title>
      <Show when={config()}>{(c) => <CreateModelForm config={c()} />}</Show>
    </>
  );
}
