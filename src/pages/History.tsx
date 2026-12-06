import { AnimatePresence, motion } from "motion/react";
import { AppWindow, ChevronDown, Code2, History as HistoryIcon, Sparkles, Trash2, Wrench, Folder } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { AnimatedNumber, Badge, Button, Card, EmptyState, ErrorBox, Item, Modal, PageHeader, Skeleton, Stagger, cx, ease, spring } from "../components/ui";
import { api } from "../lib/api";
import { formatBytes, formatDate, formatDuration, formatNumber } from "../lib/format";
import { useOnReactivate } from "../lib/page";
import { useApp } from "../lib/store";
import type { Operation } from "../lib/types";

const KIND_ICON: Record<string, typeof Sparkles> = {
  clean: Sparkles,
  dev: Code2,
  uninstall: AppWindow,
  leftovers: Folder,
  maintenance: Wrench,
};

const tone = (s: string) => (s === "completed" ? "success" : s === "failed" ? "danger" : s === "cancelled" ? "neutral" : "warning") as "success" | "danger" | "neutral" | "warning";

export function HistoryPage() {
  const { t, lang, errorText, toast, catName } = useApp();
  const [ops, setOps] = useState<Operation[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const [confirm, setConfirm] = useState(false);

  const load = useCallback(() => {
    setError(null);
    api.listHistory(500).then(setOps).catch((e) => {
      setError(errorText(e));
      setOps([]);
    });
  }, [errorText]);
  useEffect(load, [load]);
  // Les opérations faites ailleurs apparaissent en revenant sur l'historique.
  useOnReactivate(load);

  const clear = async () => {
    try {
      await api.clearHistory();
      setConfirm(false);
      setOps([]);
    } catch (e) {
      toast("error", errorText(e));
    }
  };

  const total = (ops ?? []).reduce((a, o) => a + o.freedBytes, 0);
  const ok = (ops ?? []).filter((o) => o.status === "completed").length;

  const title = (o: Operation) => {
    if (o.kind === "uninstall" || o.kind === "leftovers") return o.title || t(`history.kind.${o.kind}`);
    if (o.kind === "maintenance") return t(`system.m.${o.title}`);
    const cats = o.details?.categories ?? [];
    return cats.length ? cats.map((c) => catName(c)).join(", ") : t(`history.kind.${o.kind}`);
  };

  return (
    <>
      <PageHeader
        title={t("history.title")}
        subtitle={t("history.subtitle")}
        actions={
          ops && ops.length > 0 && (
            <Button variant="ghost" icon={<Trash2 className="size-4" />} onClick={() => setConfirm(true)}>
              {t("history.clear")}
            </Button>
          )
        }
      />
      {error && <ErrorBox text={error} onRetry={load} retryLabel={t("common.retry")} />}

      {ops === null ? (
        <div className="flex flex-col gap-2">
          {Array.from({ length: 5 }).map((_, i) => (
            <Skeleton key={i} className="h-[72px]" />
          ))}
        </div>
      ) : ops.length === 0 ? (
        <EmptyState icon={<HistoryIcon className="size-6" />} title={t("history.empty")} />
      ) : (
        <>
          <Stagger className="mb-6 grid grid-cols-3 gap-4">
            {[
              { label: t("history.totalFreed"), value: total, fmt: (v: number) => formatBytes(v, lang) },
              { label: t("history.count"), value: ops.length, fmt: (v: number) => formatNumber(v, lang) },
              { label: t("history.successRate"), value: (ok / ops.length) * 100, fmt: (v: number) => `${Math.round(v)}%` },
            ].map((s) => (
              <Item key={s.label}>
                <Card className="p-5">
                  <div className="text-xs font-medium text-fg-3">{s.label}</div>
                  <div className="mt-1 text-2xl font-semibold tracking-tight">
                    <AnimatedNumber value={s.value} format={s.fmt} />
                  </div>
                </Card>
              </Item>
            ))}
          </Stagger>

          <div className="relative">
            <div className="absolute top-2 bottom-2 left-[27px] w-px bg-line" />
            <Stagger className="flex flex-col gap-2.5">
              {ops.map((o) => {
                const Icon = KIND_ICON[o.kind] ?? Sparkles;
                const isOpen = open === o.id;
                const errors = o.details?.errors ?? [];
                return (
                  <Item key={o.id}>
                    <div className="relative flex gap-4">
                      <div className="relative z-10 mt-3 flex size-[38px] shrink-0 items-center justify-center rounded-full border border-line bg-surface text-accent shadow-card ml-2">
                        <Icon className="size-4" />
                      </div>
                      <Card className="min-w-0 flex-1 overflow-hidden">
                        <button onClick={() => setOpen(isOpen ? null : o.id)} className="flex w-full items-center gap-4 px-4 py-3 text-left cursor-pointer">
                          <div className="min-w-0 flex-1">
                            <div className="flex items-center gap-2">
                              <span className="text-xs font-semibold text-fg-3 uppercase">{t(`history.kind.${o.kind}`)}</span>
                              <Badge tone={tone(o.status)}>{t(`history.status.${o.status}`)}</Badge>
                            </div>
                            <div className="mt-0.5 truncate text-sm font-medium">{title(o)}</div>
                            <div className="text-xs text-fg-3">{formatDate(o.startedAt, lang)}</div>
                          </div>
                          {(o.kind === "clean" || o.kind === "dev" || o.kind === "leftovers") && (
                            <div className="text-right">
                              <div className="font-semibold tabular">{formatBytes(o.freedBytes, lang)}</div>
                              <div className="text-xs text-fg-3">{t("history.estimated", { v: formatBytes(o.estimatedBytes, lang) })}</div>
                            </div>
                          )}
                          <motion.span animate={{ rotate: isOpen ? 180 : 0 }} transition={spring} className="text-fg-3">
                            <ChevronDown className="size-4" />
                          </motion.span>
                        </button>
                        <AnimatePresence initial={false}>
                          {isOpen && (
                            <motion.div initial={{ height: 0, opacity: 0 }} animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={{ duration: 0.28, ease }} className="overflow-hidden">
                              <div className="grid grid-cols-5 gap-3 border-t border-line bg-surface-2/60 px-4 py-3 text-xs">
                                {[
                                  [t("clean.report.deleted"), formatNumber(o.deleted, lang)],
                                  [t("clean.report.skipped"), formatNumber(o.skipped, lang)],
                                  [t("clean.report.failed"), formatNumber(o.failed, lang)],
                                  [t("clean.report.duration"), formatDuration((o.finishedAt - o.startedAt) * 1000, lang)],
                                  [t("clean.confirm.mode"), o.trashed ? t("clean.confirm.trash") : t("clean.confirm.permanent")],
                                ].map(([k, v]) => (
                                  <div key={k}>
                                    <div className="text-fg-3">{k}</div>
                                    <div className="font-medium tabular">{v}</div>
                                  </div>
                                ))}
                              </div>
                              {errors.length > 0 && (
                                <div className="scroll-area max-h-40 border-t border-line px-4 py-2">
                                  {errors.map((e, i) => (
                                    <div key={i} className={cx("selectable py-1 text-xs", i > 0 && "border-t border-line")}>
                                      <div className="truncate font-mono">{e.path}</div>
                                      <div className="text-fg-3">{e.reason}</div>
                                    </div>
                                  ))}
                                </div>
                              )}
                            </motion.div>
                          )}
                        </AnimatePresence>
                      </Card>
                    </div>
                  </Item>
                );
              })}
            </Stagger>
          </div>
        </>
      )}

      <Modal open={confirm} onClose={() => setConfirm(false)} width={420}>
        <div className="p-7">
          <h2 className="text-lg font-semibold">{t("history.clear")}</h2>
          <p className="mt-2 text-sm text-fg-2">{t("history.clear.confirm")}</p>
          <div className="mt-6 flex justify-end gap-2">
            <Button variant="ghost" onClick={() => setConfirm(false)}>
              {t("common.cancel")}
            </Button>
            <Button variant="danger" onClick={clear}>
              {t("history.clear")}
            </Button>
          </div>
        </div>
      </Modal>
    </>
  );
}
