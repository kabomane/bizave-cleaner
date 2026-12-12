import { AnimatePresence, motion } from "motion/react";
import { AppWindow, ArrowRight, Code2, Cpu, HardDrive, History as HistoryIcon, MemoryStick, ScanSearch, Sparkles, X } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { api } from "../lib/api";
import { formatBytes, formatNumber, formatRelative, splitBytes } from "../lib/format";
import { useOnReactivate, usePageActive } from "../lib/page";
import { useApp, useJob } from "../lib/store";
import type { DiskInfo, Operation, PlanSummary } from "../lib/types";
import { AnimatedNumber, Badge, Button, Card, Item, ProgressBar, Ring, Skeleton, Sparkline, Stagger, spring } from "../components/ui";

function useLive(intervalMs = 2000) {
  const [cpu, setCpu] = useState<number[]>([]);
  const [mem, setMem] = useState<{ used: number; total: number } | null>(null);
  const active = usePageActive();
  useEffect(() => {
    if (!active) return; // page masquée : pas de rafraîchissement
    let alive = true;
    const tick = () =>
      api
        .systemSnapshot(false)
        .then((s) => {
          if (!alive) return;
          setCpu((c) => [...c.slice(-29), s.cpuUsage]);
          setMem({ used: s.memoryUsed, total: s.memoryTotal });
        })
        .catch(() => {});
    tick();
    const id = setInterval(tick, intervalMs);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, [intervalMs, active]);
  return { cpu, mem };
}

function StatCard({ icon, label, right, value, sub, footer, onClick }: { icon: ReactNode; label: string; right?: ReactNode; value: ReactNode; sub: ReactNode; footer?: ReactNode; onClick?: () => void }) {
  return (
    <Card hover onClick={onClick} className="flex h-[168px] cursor-pointer flex-col p-5">
      <div className="flex h-6 items-center justify-between gap-2">
        <span className="flex min-w-0 items-center gap-2 text-[13px] font-medium text-fg-2">
          <span className="shrink-0">{icon}</span>
          <span className="truncate">{label}</span>
        </span>
        {right}
      </div>
      <div className="mt-3 truncate text-2xl font-semibold tracking-tight tabular">{value}</div>
      <div className="truncate text-xs text-fg-3">{sub}</div>
      <div className="mt-auto">{footer}</div>
    </Card>
  );
}

export function HomePage() {
  const { t, lang, go, setHandoffPlan, errorText, toast } = useApp();
  const [disk, setDisk] = useState<DiskInfo | null>(null);
  const [last, setLast] = useState<Operation | null | undefined>(undefined);
  const [plan, setPlan] = useState<PlanSummary | null>(null);
  const job = useJob();
  const { cpu, mem } = useLive();
  const handedOff = useRef(false);

  const refresh = () => {
    api.listDrives().then((d) => setDisk(d.find((x) => x.isSystem) ?? d[0] ?? null)).catch(() => {});
    api.listHistory(1).then((h) => setLast(h[0] ?? null)).catch(() => setLast(null));
  };
  useEffect(refresh, []);
  // Retour sur l'accueil : espace disque et dernière opération à jour.
  useOnReactivate(refresh);

  useEffect(
    () => () => {
      if (plan && !handedOff.current) api.discardPlan(plan.planId).catch(() => {});
    },
    [plan],
  );

  const quickScan = async () => {
    try {
      if (plan && !handedOff.current) api.discardPlan(plan.planId).catch(() => {});
      handedOff.current = false;
      setPlan(null);
      // Mole est le moteur principal quand il est disponible ; sinon le moteur intégré.
      const engines = await api.enginesInfo().catch(() => []);
      const useMole = engines.some((e) => e.id === "mole" && e.available);
      let ids: string[] = [];
      if (!useMole) {
        const cats = await api.listCategories();
        ids = cats.filter((c) => c.group === "clean" && c.available && c.risk === "low" && !c.requiresAdmin && !c.driveScoped).map((c) => c.id);
      }
      const p = await job.run((id) => api.scan(id, useMole ? { categories: [], engine: "mole" } : { categories: ids }));
      setPlan(p);
    } catch (e) {
      if ((e as { code?: string })?.code !== "cancelled") toast("error", errorText(e));
    }
  };

  const review = () => {
    if (!plan) return;
    handedOff.current = true;
    setHandoffPlan(plan);
    go("clean");
  };

  const hour = new Date().getHours();
  const usedRatio = disk ? 1 - disk.available / disk.total : 0;
  const lastCpu = cpu[cpu.length - 1] ?? 0;

  return (
    <div>
      <div className="mb-7">
        <motion.h1 initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} className="font-[family-name:var(--font-display)] text-[30px] font-semibold tracking-tight">
          {hour >= 18 || hour < 5 ? t("home.greeting.evening") : t("home.greeting.morning")}
        </motion.h1>
        <motion.p initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ delay: 0.08 }} className="mt-1 text-sm text-fg-2">
          {t("home.subtitle")}
        </motion.p>
      </div>

      <Stagger className="grid grid-cols-12 gap-4">
        {/* Analyse rapide */}
        <Item className="col-span-7">
          <Card className="relative h-full overflow-hidden p-6">
            <div className="pointer-events-none absolute -top-28 -right-24 size-72 rounded-full grad-accent opacity-[0.14] blur-3xl" />
            <div className="relative flex h-full flex-col">
              <div className="flex items-center gap-2 text-[13px] font-medium text-fg-2">
                <Sparkles className="size-4 text-accent" />
                {t("home.cleanable")}
              </div>
              <AnimatePresence mode="wait">
                {job.running ? (
                  <motion.div key="run" initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }} className="mt-5 flex-1">
                    <div className="flex items-baseline gap-2">
                      <span className="text-4xl font-semibold tracking-tight tabular">
                        <AnimatedNumber value={job.progress?.bytes ?? 0} format={(v) => formatBytes(v, lang)} />
                      </span>
                    </div>
                    <div className="mt-1 text-sm text-fg-3 tabular">{t("common.items", { n: formatNumber(job.progress?.current ?? 0, lang) })}</div>
                    <ProgressBar indeterminate className="mt-5" />
                    <Button className="mt-5" size="sm" variant="ghost" icon={<X className="size-3.5" />} onClick={job.cancel}>
                      {t("common.cancel")}
                    </Button>
                  </motion.div>
                ) : plan ? (
                  <motion.div key="res" initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }} className="mt-4 flex-1">
                    <div className="flex items-baseline gap-2">
                      <span className="text-grad text-6xl font-semibold tracking-tight">
                        <AnimatedNumber value={plan.totalBytes} format={(v) => splitBytes(v, lang)[0]} />
                      </span>
                      <span className="text-2xl font-semibold text-fg-2">{splitBytes(plan.totalBytes, lang)[1]}</span>
                    </div>
                    <div className="mt-1 text-sm text-fg-3">
                      {t("home.cleanable.found")} · {t("common.items", { n: formatNumber(plan.totalItems, lang) })}
                    </div>
                    <div className="mt-6 flex gap-2">
                      <Button variant="primary" icon={<ArrowRight className="size-4" />} onClick={review}>
                        {t("home.review")}
                      </Button>
                      <Button variant="ghost" onClick={quickScan}>
                        {t("home.reanalyze")}
                      </Button>
                    </div>
                  </motion.div>
                ) : (
                  <motion.div key="idle" initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }} className="mt-4 flex-1">
                    <p className="max-w-sm text-sm leading-relaxed text-fg-2">{t("home.cleanable.hint")}</p>
                    <Button className="mt-6" variant="primary" size="lg" icon={<ScanSearch className="size-[18px]" />} onClick={quickScan}>
                      {t("home.analyze")}
                    </Button>
                  </motion.div>
                )}
              </AnimatePresence>
            </div>
          </Card>
        </Item>

        {/* Disque système */}
        <Item className="col-span-5">
          <Card className="flex h-full items-center gap-6 p-6">
            {disk ? (
              <>
                <Ring value={usedRatio} size={136} stroke={13}>
                  <div className="text-2xl font-semibold tabular">
                    <AnimatedNumber value={usedRatio * 100} format={(v) => `${Math.round(v)}%`} />
                  </div>
                  <div className="text-[11px] text-fg-3">{t("home.used")}</div>
                </Ring>
                <div className="min-w-0">
                  <div className="flex items-center gap-2 text-[13px] font-medium text-fg-2">
                    <HardDrive className="size-4" />
                    {t("home.disk")}
                  </div>
                  <div className="mt-2 text-2xl font-semibold tabular">{formatBytes(disk.available, lang)}</div>
                  <div className="text-sm text-fg-3">
                    {t("common.free", { v: "" }).trim()} · {t("common.of", { v: formatBytes(disk.total, lang) })}
                  </div>
                  <div className="mt-3 font-mono text-xs text-fg-3">
                    {disk.mount} · {disk.fileSystem}
                  </div>
                </div>
              </>
            ) : (
              <Skeleton className="h-[136px] w-full" />
            )}
          </Card>
        </Item>

        <Item className="col-span-4">
          <StatCard
            icon={<Cpu className="size-4" />}
            label={t("home.cpu")}
            value={`${Math.round(lastCpu)}%`}
            sub={t("home.cpu.sub")}
            onClick={() => go("system")}
            footer={<Sparkline data={cpu} max={100} height={36} />}
          />
        </Item>

        <Item className="col-span-4">
          <StatCard
            icon={<MemoryStick className="size-4" />}
            label={t("home.memory")}
            right={mem ? <span className="text-sm font-semibold tabular">{Math.round((mem.used / mem.total) * 100)}%</span> : null}
            value={mem ? formatBytes(mem.used, lang) : "—"}
            sub={mem ? t("common.of", { v: formatBytes(mem.total, lang) }) : ""}
            onClick={() => go("system")}
            footer={<ProgressBar value={mem ? mem.used / mem.total : 0} />}
          />
        </Item>

        <Item className="col-span-4">
          {last === undefined ? (
            <Skeleton className="h-[168px]" />
          ) : (
            <StatCard
              icon={<HistoryIcon className="size-4" />}
              label={t("home.lastOp")}
              right={last ? <Badge tone={last.status === "completed" ? "success" : last.status === "failed" ? "danger" : "warning"}>{t(`history.status.${last.status}`)}</Badge> : null}
              value={last ? (last.freedBytes > 0 ? formatBytes(last.freedBytes, lang) : t(`history.kind.${last.kind}`)) : "—"}
              sub={last ? `${t(`history.kind.${last.kind}`)} · ${formatRelative(last.finishedAt, lang)}` : t("home.lastOp.none")}
              onClick={() => go("history")}
              footer={
                <span className="flex items-center gap-1 text-xs font-medium text-accent">
                  {t("home.lastOp.see")}
                  <ArrowRight className="size-3.5" />
                </span>
              }
            />
          )}
        </Item>
      </Stagger>

      <motion.h2 initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ delay: 0.35 }} className="mt-9 mb-3 text-[13px] font-semibold tracking-wide text-fg-2 uppercase">
        {t("home.quick")}
      </motion.h2>
      <Stagger className="grid grid-cols-3 gap-4">
        {[
          { icon: AppWindow, label: t("home.quick.apps"), page: "apps" as const },
          { icon: HardDrive, label: t("home.quick.storage"), page: "storage" as const },
          { icon: Code2, label: t("home.quick.dev"), page: "dev" as const },
        ].map((q) => (
          <Item key={q.page}>
            <Card hover className="group flex cursor-pointer items-center gap-3 p-4" onClick={() => go(q.page)}>
              <div className="flex size-10 items-center justify-center rounded-xl bg-accent-soft text-accent">
                <q.icon className="size-5" />
              </div>
              <span className="flex-1 text-sm font-medium">{q.label}</span>
              <motion.span className="text-fg-3" initial={false} whileHover={{ x: 3 }} transition={spring}>
                <ArrowRight className="size-4 transition-transform group-hover:translate-x-1" />
              </motion.span>
            </Card>
          </Item>
        ))}
      </Stagger>
    </div>
  );
}
