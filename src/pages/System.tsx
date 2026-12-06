import { motion } from "motion/react";
import { ArrowDown, ArrowUp, Activity, Clock, Cpu, Gauge, HardDrive, MemoryStick, Monitor, Network, Settings2, Wifi } from "lucide-react";
import { useEffect, useState } from "react";
import { AnimatedNumber, Button, Card, Item, PageHeader, Ring, Skeleton, Sparkline, Stagger, SectionTitle, ease } from "../components/ui";
import { api } from "../lib/api";
import { formatBytes, formatUptime } from "../lib/format";
import { usePageActive } from "../lib/page";
import { useApp } from "../lib/store";
import type { SystemSnapshot } from "../lib/types";

const ACTIONS = [
  { id: "flush_dns", icon: Wifi, run: true },
  { id: "disk_cleanup", icon: HardDrive, run: false },
  { id: "defrag", icon: Gauge, run: false },
  { id: "storage_sense", icon: Settings2, run: false },
  { id: "resource_monitor", icon: Activity, run: false },
];

export function SystemPage() {
  const { t, lang, toast, errorText, info } = useApp();
  const [snap, setSnap] = useState<SystemSnapshot | null>(null);
  const [cpuHist, setCpuHist] = useState<number[]>([]);
  const [rxHist, setRxHist] = useState<number[]>([]);
  const [txHist, setTxHist] = useState<number[]>([]);
  const [busy, setBusy] = useState<string | null>(null);

  const active = usePageActive();
  useEffect(() => {
    if (!active) return; // page masquée : pas de rafraîchissement
    let alive = true;
    let n = 0;
    const tick = () =>
      api
        .systemSnapshot(n++ % 3 === 0)
        .then((s) => {
          if (!alive) return;
          setSnap((prev) => (s.processes.length === 0 && prev ? { ...s, processes: prev.processes } : s));
          setCpuHist((h) => [...h.slice(-59), s.cpuUsage]);
          setRxHist((h) => [...h.slice(-59), s.netRxPerSec]);
          setTxHist((h) => [...h.slice(-59), s.netTxPerSec]);
        })
        .catch(() => {});
    tick();
    const id = setInterval(tick, 1500);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, [active]);

  const run = async (id: string) => {
    setBusy(id);
    try {
      await api.runMaintenance(id);
      toast("success", `${t(`system.m.${id}`)} · ${t("system.m.done")}`);
    } catch (e) {
      toast("error", errorText(e));
    } finally {
      setBusy(null);
    }
  };

  const mem = snap ? snap.memoryUsed / Math.max(1, snap.memoryTotal) : 0;
  const netMax = Math.max(1, ...rxHist, ...txHist);

  return (
    <>
      <PageHeader title={t("system.title")} subtitle={t("system.subtitle")} />
      {!snap ? (
        <div className="grid grid-cols-3 gap-4">
          <Skeleton className="h-[230px]" />
          <Skeleton className="h-[230px]" />
          <Skeleton className="h-[230px]" />
        </div>
      ) : (
        <Stagger className="grid grid-cols-12 gap-4">
          <Item className="col-span-4">
            <Card className="h-full p-5">
              <div className="flex items-center gap-2 text-[13px] font-medium text-fg-2">
                <Cpu className="size-4" />
                {t("system.cpu")}
              </div>
              <div className="mt-4 flex items-center gap-5">
                <Ring value={snap.cpuUsage / 100} size={108} stroke={10}>
                  <span className="text-xl font-semibold tabular">
                    <AnimatedNumber value={snap.cpuUsage} format={(v) => `${Math.round(v)}%`} />
                  </span>
                </Ring>
                <div className="min-w-0 text-xs text-fg-3">
                  <div className="line-clamp-2 text-[13px] font-medium text-fg">{snap.cpuBrand}</div>
                  <div className="mt-1">
                    {snap.cpuCores.length} {t("system.cores").toLowerCase()} · {(snap.cpuFrequency / 1000).toFixed(1)} GHz
                  </div>
                </div>
              </div>
              <div className="mt-4">
                <Sparkline data={cpuHist} max={100} height={40} />
              </div>
            </Card>
          </Item>

          <Item className="col-span-4">
            <Card className="h-full p-5">
              <div className="flex items-center gap-2 text-[13px] font-medium text-fg-2">
                <MemoryStick className="size-4" />
                {t("system.memory")}
              </div>
              <div className="mt-4 flex items-center gap-5">
                <Ring value={mem} size={108} stroke={10}>
                  <span className="text-xl font-semibold tabular">
                    <AnimatedNumber value={mem * 100} format={(v) => `${Math.round(v)}%`} />
                  </span>
                </Ring>
                <div className="text-sm">
                  <div className="font-semibold tabular">{formatBytes(snap.memoryUsed, lang)}</div>
                  <div className="text-xs text-fg-3">{t("common.of", { v: formatBytes(snap.memoryTotal, lang) })}</div>
                  <div className="mt-3 text-xs text-fg-3">{t("system.swap")}</div>
                  <div className="text-xs font-medium tabular">
                    {formatBytes(snap.swapUsed, lang)} / {formatBytes(snap.swapTotal, lang)}
                  </div>
                </div>
              </div>
            </Card>
          </Item>

          <Item className="col-span-4">
            <Card className="h-full p-5">
              <div className="flex items-center gap-2 text-[13px] font-medium text-fg-2">
                <Network className="size-4" />
                {t("system.network")}
              </div>
              <div className="mt-4 grid grid-cols-2 gap-3">
                <div>
                  <div className="flex items-center gap-1 text-xs text-fg-3">
                    <ArrowDown className="size-3 text-accent-2" />
                    {t("system.download")}
                  </div>
                  <div className="font-semibold tabular">{formatBytes(snap.netRxPerSec, lang)}/s</div>
                </div>
                <div>
                  <div className="flex items-center gap-1 text-xs text-fg-3">
                    <ArrowUp className="size-3 text-accent" />
                    {t("system.upload")}
                  </div>
                  <div className="font-semibold tabular">{formatBytes(snap.netTxPerSec, lang)}/s</div>
                </div>
              </div>
              <div className="relative mt-4 h-[72px]">
                <div className="absolute inset-0">
                  <Sparkline data={rxHist} max={netMax} height={72} color="var(--accent-2)" />
                </div>
                <div className="absolute inset-0">
                  <Sparkline data={txHist} max={netMax} height={72} color="var(--accent)" />
                </div>
              </div>
            </Card>
          </Item>

          <Item className="col-span-8">
            <Card className="h-full p-5">
              <SectionTitle>{t("system.cores")}</SectionTitle>
              <div className="flex h-28 items-end gap-1.5">
                {snap.cpuCores.map((c, i) => (
                  <div key={i} className="flex h-full flex-1 flex-col justify-end rounded-md bg-surface-3">
                    <motion.div
                      className="rounded-md grad-accent"
                      animate={{ height: `${Math.max(3, c)}%` }}
                      transition={{ duration: 0.6, ease }}
                    />
                  </div>
                ))}
              </div>
            </Card>
          </Item>

          <Item className="col-span-4">
            <Card className="h-full p-5">
              <div className="flex flex-col gap-3.5 text-sm">
                <div className="flex items-start gap-3">
                  <Monitor className="mt-0.5 size-4 text-fg-3" />
                  <div className="min-w-0">
                    <div className="text-xs text-fg-3">{t("system.os")}</div>
                    <div className="truncate font-medium">{snap.osName}</div>
                  </div>
                </div>
                <div className="flex items-start gap-3">
                  <Cpu className="mt-0.5 size-4 text-fg-3" />
                  <div>
                    <div className="text-xs text-fg-3">{t("system.host")}</div>
                    <div className="font-medium">{snap.hostName}</div>
                  </div>
                </div>
                <div className="flex items-start gap-3">
                  <Clock className="mt-0.5 size-4 text-fg-3" />
                  <div>
                    <div className="text-xs text-fg-3">{t("system.uptime")}</div>
                    <div className="font-medium tabular">{formatUptime(snap.uptime, lang)}</div>
                  </div>
                </div>
              </div>
            </Card>
          </Item>

          <Item className="col-span-12">
            <Card className="p-5">
              <SectionTitle>{t("system.processes")}</SectionTitle>
              <div className="grid grid-cols-2 gap-x-8">
                {snap.processes.map((p, i) => (
                  <motion.div
                    key={p.pid}
                    layout
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1 }}
                    transition={{ delay: i * 0.03 }}
                    className="flex items-center gap-3 border-b border-line py-2 text-sm last:border-0"
                  >
                    <span className="w-5 text-xs text-fg-3 tabular">{i + 1}</span>
                    <span className="min-w-0 flex-1 truncate">{p.name}</span>
                    <span className="w-14 text-right text-xs text-fg-3 tabular">{p.cpu.toFixed(1)}%</span>
                    <span className="w-20 text-right font-medium tabular">{formatBytes(p.memory, lang)}</span>
                  </motion.div>
                ))}
              </div>
            </Card>
          </Item>
        </Stagger>
      )}

      <div className="mt-9">
        <SectionTitle>{t("system.maintenance")}</SectionTitle>
        <Stagger className="grid grid-cols-3 gap-3">
          {ACTIONS.filter(() => info?.platform !== "macos" && info?.platform !== "linux").map((a) => (
            <Item key={a.id}>
              <Card hover className="flex h-full flex-col p-4">
                <div className="flex items-center gap-3">
                  <div className="flex size-9 items-center justify-center rounded-xl bg-accent-soft text-accent">
                    <a.icon className="size-[18px]" />
                  </div>
                  <span className="font-medium">{t(`system.m.${a.id}`)}</span>
                </div>
                <p className="mt-2 flex-1 text-[12.5px] text-fg-2">{t(`system.m.${a.id}.desc`)}</p>
                <div className="mt-3">
                  <Button size="sm" variant={a.run ? "subtle" : "ghost"} loading={busy === a.id} onClick={() => run(a.id)}>
                    {a.run ? t("system.m.run") : t("system.m.open")}
                  </Button>
                </div>
              </Card>
            </Item>
          ))}
        </Stagger>
      </div>
    </>
  );
}
