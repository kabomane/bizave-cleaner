import { CleanFlow } from "../components/CleanFlow";
import { PageHeader } from "../components/ui";
import { useApp } from "../lib/store";

export function CleanPage() {
  const { t } = useApp();
  return (
    <>
      <PageHeader title={t("clean.title")} subtitle={t("clean.subtitle")} />
      <CleanFlow group="clean" />
    </>
  );
}

export function DevPage() {
  const { t } = useApp();
  return (
    <>
      <PageHeader title={t("dev.title")} subtitle={t("dev.subtitle")} />
      <CleanFlow group="dev" />
    </>
  );
}
