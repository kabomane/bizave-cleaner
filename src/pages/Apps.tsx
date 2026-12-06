import { AnimatePresence, motion } from "motion/react";
import { AppWindow, ExternalLink, PackageX, RefreshCw, Search, Trash2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { ConfirmModal, PlanList, ReportView, type Review } from "../components/CleanFlow";
import { Badge, Button, Card, EmptyState, ErrorBox, IconButton, Modal, Notice, PageHeader, ProgressBar, Segmented, Skeleton, SuccessMark, Swap, cx, ease } from "../components/ui";
import { api, isAppError } from "../lib/api";
import { formatBytes, formatNumber } from "../lib/format";
import { useApp, useJob } from "../lib/store";
import type { ActionResult, AppEntry, PlanSummary } from "../lib/types";

type Step = "confirm" | "running" | "outcome" | "leftovers-scan" | "leftovers" | "leftovers-exec" | "report";

function Avatar({ name }: { name: string }) {
  const h = [...name].reduce((a, c) => a + c.charCodeAt(0), 0) % 360;
  return (
    <div
      className="flex size-10 shrink-0 items-center justify-center rounded-xl text-[15px] font-semibold"
      style={{ background: `hsl(${h} 75% 55% / 0.14)`, color: `hsl(${h} 60% 45%)` }}
    >
      {name.trim().charAt(0).toUpperCase()}
    </div>
  );
}

export function AppsPage() {
  const { t, lang, errorText, toast } = useApp();
  const [apps, setApps] = useState<AppEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<"name" | "size">("name");
  const [target, setTarget] = useState<AppEntry | null>(null);
  const [step, setStep] = useState<Step>("confirm");
  const [removed, setRemoved] = useState(false);
  const [plan, setPlan] = useState<PlanSummary | null>(null);
  const [review, setReview] = useState<Review>({ included: new Set(), excluded: new Set() });
  const [confirmLeft, setConfirmLeft] = useState(false);
  const [result, setResult] = useState<ActionResult | null>(null);
  const [checking, setChecking] = useState(false);
  const job = useJob();

  const load = useCallback(() => {
    setError(null);
    setApps(null);
    api.listApps().then(setApps).catch((e) => {
      setError(errorText(e));
      setApps([]);
    });
  }, [errorText]);
  useEffect(load, [load]);

  const list = useMemo(() => {
    const q = query.trim().toLowerCase();
    const l = (apps ?? []).filter((a) => !q || a.name.toLowerCase().includes(q) || (a.publisher ?? "").toLowerCase().includes(q));
    return sort === "size" ? [...l].sort((a, b) => (b.sizeBytes ?? 0) - (a.sizeBytes ?? 0)) : l;
  }, [apps, query, sort]);
  const maxSize = Math.max(1, ...(apps ?? []).map((a) => a.sizeBytes ?? 0));

  const open = (a: AppEntry) => {
    setTarget(a);
    setStep("confirm");
    setPlan(null);
    setResult(null);
  };

  const close = () => {
    if (step === "running" || step === "leftovers-exec" || step === "leftovers-scan") return;
    if (plan) api.discardPlan(plan.planId).catch(() => {});
    // Après une tentative de désinstallation, la liste est relue pour refléter l'état réel.
    const tried = step !== "confirm";
    setTarget(null);
    if (removed) setApps((l) => l?.filter((a) => a.id !== target?.id) ?? l);
    if (tried) refresh();
    setRemoved(false);
  };

  /** Relit la liste sans l'effacer (pas de squelette) ; renvoie la nouvelle liste. */
  const refresh = async () => {
    try {
      const l = await api.listApps();
      setApps(l);
      return l;
    } catch {
      return null;
    }
  };

  const recheck = async () => {
    if (!target) return;
    setChecking(true);
    const l = await refresh();
    setChecking(false);
    if (l && !l.some((a) => a.id === target.id)) setRemoved(true);
    else toast("info", t("apps.notRemoved", { name: target.name }));
  };

  const uninstall = async () => {
    if (!target) return;
    setStep("running");
    try {
      const out = await api.uninstallApp(target.id, target.name);
      setRemoved(!out.stillInstalled);
      setStep("outcome");
    } catch (e) {
      if (isAppError(e) && e.code === "not_found") {
        // Déjà désinstallée (liste pas encore à jour) : on la retire simplement.
        toast("info", t("apps.alreadyGone", { name: target.name }));
        setApps((l) => l?.filter((a) => a.id !== target.id) ?? l);
        setTarget(null);
        setStep("confirm");
        refresh();
        return;
      }
      toast("error", errorText(e));
      setStep("confirm");
    }
  };

  const scanLeftovers = async () => {
    if (!target) return;
    setStep("leftovers-scan");
    try {
      const p = await job.run((id) => api.scanLeftovers(id, target.name, target.publisher, target.installLocation));
      setPlan(p);
      setReview({ included: new Set(p.categories.filter((c) => c.itemCount > 0).map((c) => c.id)), excluded: new Set() });
      setStep("leftovers");
    } catch (e) {
      toast("error", errorText(e));
      setStep("outcome");
    }
  };

  const cleanLeftovers = async () => {
    if (!plan) return;
    setConfirmLeft(false);
    setStep("leftovers-exec");
    try {
      const r = await job.run((id) =>
        api.execute(id, { planId: plan.planId, categories: [...review.included], excludedPaths: [...review.excluded], useTrash: true }),
      );
      setPlan(null);
      setResult(r);
      setStep("report");
    } catch (e) {
      toast("error", errorText(e));
      setStep("leftovers");
    }
  };

  return (
    <>
      <PageHeader
        title={t("apps.title")}
        subtitle={t("apps.subtitle")}
        actions={
          <IconButton label="Actualiser" onClick={load}>
            <motion.span animate={{ rotate: apps === null ? 360 : 0 }} transition={{ repeat: apps === null ? Infinity : 0, duration: 1, ease: "linear" }}>
              <RefreshCw className="size-4" />
            </motion.span>
          </IconButton>
        }
      />

      <div className="mb-4 flex items-center gap-3">
        <div className="relative flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-3.5 size-4 -translate-y-1/2 text-fg-3" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t("apps.search")}
            className="h-11 w-full rounded-xl border border-line-strong bg-surface pr-4 pl-10 text-sm shadow-card outline-none transition-colors focus:border-accent"
          />
        </div>
        <Segmented
          value={sort}
          onChange={setSort}
          options={[
            { value: "name", label: t("apps.sort.name") },
            { value: "size", label: t("apps.sort.size") },
          ]}
        />
      </div>

      {error && <ErrorBox text={error} onRetry={load} retryLabel={t("common.retry")} />}

      {apps === null ? (
        <div className="flex flex-col gap-2">
          {Array.from({ length: 8 }).map((_, i) => (
            <Skeleton key={i} className="h-[66px]" />
          ))}
        </div>
      ) : list.length === 0 ? (
        <EmptyState icon={<AppWindow className="size-6" />} title={t("apps.empty")} />
      ) : (
        <>
          <div className="mb-2 text-xs text-fg-3">{t("apps.count", { n: formatNumber(list.length, lang) })}</div>
          <Card className="overflow-hidden">
            <AnimatePresence initial={false}>
              {list.map((a, i) => (
                <motion.div
                  key={a.id}
                  layout
                  initial={{ opacity: 0, y: 8 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, height: 0 }}
                  transition={{ duration: 0.3, delay: Math.min(i, 14) * 0.02, ease }}
                  className={cx("group flex items-center gap-4 px-4 py-3", i > 0 && "border-t border-line")}
                >
                  <Avatar name={a.name} />
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="truncate font-medium">{a.name}</span>
                      {a.version && <span className="shrink-0 text-xs text-fg-3">{a.version}</span>}
                    </div>
                    <div className="mt-0.5 flex items-center gap-2 text-xs text-fg-3">
                      <span className="truncate">{a.publisher ?? "—"}</span>
                      <Badge tone="neutral">{a.scope === "user" ? t("apps.user") : t("apps.machine")}</Badge>
                    </div>
                  </div>
                  <div className="w-36 shrink-0">
                    <div className="text-right text-sm font-medium tabular">{a.sizeBytes ? formatBytes(a.sizeBytes, lang) : "—"}</div>
                    <div className="mt-1.5 h-1 overflow-hidden rounded-full bg-surface-3">
                      <motion.div
                        className="h-full rounded-full grad-accent"
                        initial={{ width: 0 }}
                        animate={{ width: `${((a.sizeBytes ?? 0) / maxSize) * 100}%` }}
                        transition={{ duration: 0.8, ease, delay: 0.1 }}
                      />
                    </div>
                  </div>
                  <div className="w-36 shrink-0 text-right">
                    {a.canUninstall ? (
                      <Button size="sm" variant="ghost" className="opacity-70 group-hover:opacity-100" icon={<Trash2 className="size-3.5" />} onClick={() => open(a)}>
                        {t("apps.uninstall")}
                      </Button>
                    ) : (
                      <span className="text-xs text-fg-3">{t("apps.noUninstaller")}</span>
                    )}
                  </div>
                </motion.div>
              ))}
            </AnimatePresence>
          </Card>
        </>
      )}

      <Modal open={!!target && !confirmLeft} onClose={close} width={step === "leftovers" || step === "report" ? 720 : 480} dismissable={!["running", "leftovers-exec", "leftovers-scan"].includes(step)}>
        {target && (
          <div className="p-7">
            <Swap id={step}>
              {step === "confirm" && (
                <div>
                  <Avatar name={target.name} />
                  <h2 className="mt-4 text-xl font-semibold">{t("apps.confirm.title", { name: target.name })}</h2>
                  <p className="mt-2 text-sm text-fg-2">{t("apps.confirm.body")}</p>
                  <div className="mt-4 flex flex-wrap gap-1.5">
                    {target.publisher && <Badge>{target.publisher}</Badge>}
                    {target.version && <Badge>{target.version}</Badge>}
                    {target.isMsi && <Badge tone="accent">MSI</Badge>}
                  </div>
                  <div className="mt-7 flex justify-end gap-2">
                    <Button variant="ghost" onClick={close}>
                      {t("common.cancel")}
                    </Button>
                    <Button variant="danger" icon={<ExternalLink className="size-4" />} onClick={uninstall}>
                      {t("apps.confirm.go")}
                    </Button>
                  </div>
                </div>
              )}
              {step === "running" && (
                <div className="py-6 text-center">
                  <h2 className="text-lg font-semibold">{t("apps.running")}</h2>
                  <p className="mt-1 text-sm text-fg-2">{t("apps.running.hint")}</p>
                  <ProgressBar indeterminate className="mt-6" />
                </div>
              )}
              {step === "outcome" && (
                <div className="flex flex-col items-center py-2 text-center">
                  <SuccessMark tone={removed ? "success" : "warning"} />
                  <h2 className="mt-5 text-lg font-semibold">{removed ? t("apps.removed", { name: target.name }) : t("apps.notRemoved", { name: target.name })}</h2>
                  {!removed && <p className="mt-1 text-sm text-fg-2">{t("apps.notRemoved.hint")}</p>}
                  <div className="mt-7 flex gap-2">
                    <Button variant="ghost" onClick={close}>
                      {t("common.close")}
                    </Button>
                    {!removed && (
                      <Button variant="subtle" icon={<RefreshCw className={cx("size-4", checking && "animate-spin")} />} disabled={checking} onClick={recheck}>
                        {t("apps.recheck")}
                      </Button>
                    )}
                    {removed && (
                      <Button variant="primary" icon={<Search className="size-4" />} onClick={scanLeftovers}>
                        {t("apps.leftovers.scan")}
                      </Button>
                    )}
                  </div>
                </div>
              )}
              {step === "leftovers-scan" && (
                <div className="py-6 text-center">
                  <h2 className="text-lg font-semibold">{t("apps.leftovers.scanning")}</h2>
                  <ProgressBar indeterminate className="mt-6" />
                </div>
              )}
              {step === "leftovers" && plan && (
                <div>
                  {plan.totalItems === 0 ? (
                    <EmptyState
                      icon={<PackageX className="size-6" />}
                      title={t("apps.leftovers.none")}
                      action={
                        <Button variant="primary" onClick={close}>
                          {t("common.done")}
                        </Button>
                      }
                    />
                  ) : (
                    <>
                      <h2 className="text-lg font-semibold">{t("apps.leftovers.found")}</h2>
                      <div className="mt-2 mb-4">
                        <Notice>{t("apps.leftovers.hint")}</Notice>
                      </div>
                      <PlanList plan={plan} review={review} onChange={setReview} />
                      <div className="mt-6 flex justify-end gap-2">
                        <Button variant="ghost" onClick={close}>
                          {t("common.cancel")}
                        </Button>
                        <Button variant="primary" icon={<Trash2 className="size-4" />} disabled={review.included.size === 0} onClick={() => setConfirmLeft(true)}>
                          {t("apps.leftovers.go")}
                        </Button>
                      </div>
                    </>
                  )}
                </div>
              )}
              {step === "leftovers-exec" && (
                <div className="py-6 text-center">
                  <h2 className="text-lg font-semibold">{t("clean.executing")}</h2>
                  <ProgressBar indeterminate className="mt-6" />
                </div>
              )}
              {step === "report" && result && <ReportView result={result} onDone={close} />}
            </Swap>
          </div>
        )}
      </Modal>

      <ConfirmModal
        open={confirmLeft}
        plan={plan}
        review={review}
        useTrash
        setUseTrash={() => {}}
        onClose={() => setConfirmLeft(false)}
        onConfirm={cleanLeftovers}
      />
    </>
  );
}
