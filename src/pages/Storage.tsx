import { AnimatePresence, motion } from "motion/react";
import { ChevronLeft, ChevronRight, ExternalLink, File, Folder, FolderOpen, HardDrive, Lock, Usb } from "lucide-react";
import { useEffect, useState } from "react";
import { ScanningView } from "../components/CleanFlow";
import { Badge, Button, Card, EmptyState, ErrorBox, IconButton, Item, Notice, PageHeader, Skeleton, Stagger, Swap, cx, ease } from "../components/ui";
import { api, pickFolder } from "../lib/api";
import { formatBytes, formatNumber } from "../lib/format";
import { useApp, useJob } from "../lib/store";
import type { DiskInfo, NodeView } from "../lib/types";

const PALETTE = ["#19c3b2", "#1f8fff", "#7c5cff", "#f59e0b", "#ef476f", "#22c55e", "#06b6d4", "#a855f7"];

function Breadcrumb({ view, onNav }: { view: NodeView; onNav: (p: string) => void }) {
  const rootNorm = view.root.replace(/[\\/]+$/, "");
  const rel = view.path.replace(/[\\/]+$/, "").slice(rootNorm.length).split(/[\\/]/).filter(Boolean);
  const crumbs = [{ label: view.root, path: view.root }];
  let acc = rootNorm;
  for (const r of rel) {
    acc = `${acc}\\${r}`;
    crumbs.push({ label: r, path: acc });
  }
  return (
    <div className="flex min-w-0 flex-wrap items-center gap-1 text-sm">
      {crumbs.map((c, i) => (
        <motion.span key={c.path} layout initial={{ opacity: 0, x: -6 }} animate={{ opacity: 1, x: 0 }} className="flex items-center gap-1">
          {i > 0 && <ChevronRight className="size-3.5 text-fg-3" />}
          <button
            onClick={() => onNav(c.path)}
            className={cx("max-w-[220px] truncate rounded-md px-1.5 py-0.5 cursor-pointer hover:bg-surface-3", i === crumbs.length - 1 ? "font-semibold text-fg" : "text-fg-2")}
          >
            {c.label}
          </button>
        </motion.span>
      ))}
    </div>
  );
}

export function StoragePage() {
  const { t, lang, errorText, toast } = useApp();
  const [drives, setDrives] = useState<DiskInfo[] | null>(null);
  const [view, setView] = useState<NodeView | null>(null);
  const [scanning, setScanning] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dir, setDir] = useState(1);
  const job = useJob();

  useEffect(() => {
    api.listDrives().then(setDrives).catch((e) => {
      setError(errorText(e));
      setDrives([]);
    });
  }, [errorText]);

  const analyze = async (path: string) => {
    setError(null);
    setScanning(path);
    try {
      const v = await job.run((id) => api.analyzePath(id, path));
      setDir(1);
      setView(v);
    } catch (e) {
      if ((e as { code?: string })?.code !== "cancelled") setError(errorText(e));
    } finally {
      setScanning(null);
    }
  };

  const nav = async (path: string | null, d: number) => {
    if (!view) return;
    try {
      const v = await api.analysisView(view.analysisId, path);
      setDir(d);
      setView(v);
    } catch (e) {
      toast("error", errorText(e));
    }
  };

  const reveal = (p: string) => api.revealPath(p).catch((e) => toast("error", errorText(e)));
  const phase = scanning ? "scan" : view ? "view" : "drives";
  const maxEntry = Math.max(1, ...(view?.entries.map((e) => e.size) ?? [1]));

  return (
    <>
      <PageHeader
        title={t("storage.title")}
        subtitle={t("storage.subtitle")}
        actions={
          !scanning && (
            <Button
              variant="secondary"
              icon={<FolderOpen className="size-4" />}
              onClick={async () => {
                const f = await pickFolder();
                if (f) analyze(f);
              }}
            >
              {t("storage.pick")}
            </Button>
          )
        }
      />
      {error && (
        <div className="mb-4">
          <ErrorBox text={error} />
        </div>
      )}

      <Swap id={phase}>
        {phase === "drives" && (
          <div>
            <h2 className="mb-3 text-[13px] font-semibold tracking-wide text-fg-2 uppercase">{t("storage.drives")}</h2>
            {!drives ? (
              <div className="grid grid-cols-2 gap-4">
                <Skeleton className="h-[150px]" />
                <Skeleton className="h-[150px]" />
              </div>
            ) : (
              <Stagger className="grid grid-cols-2 gap-4">
                {drives.map((d) => {
                  const used = 1 - d.available / d.total;
                  return (
                    <Item key={d.mount}>
                      <Card hover className="p-5">
                        <div className="flex items-start gap-3.5">
                          <div className="flex size-11 items-center justify-center rounded-xl bg-accent-soft text-accent">
                            {d.removable ? <Usb className="size-5" /> : <HardDrive className="size-5" />}
                          </div>
                          <div className="min-w-0 flex-1">
                            <div className="flex items-center gap-2">
                              <span className="font-semibold">{d.mount}</span>
                              <span className="truncate text-sm text-fg-2">{d.name}</span>
                              {d.isSystem && <Badge tone="accent">{t("storage.system")}</Badge>}
                              {d.removable && <Badge>{t("storage.removable")}</Badge>}
                            </div>
                            <div className="mt-0.5 text-xs text-fg-3">{d.fileSystem}</div>
                          </div>
                        </div>
                        <div className="mt-5 h-2.5 overflow-hidden rounded-full bg-surface-3">
                          <motion.div
                            className={cx("h-full rounded-full", used > 0.9 ? "bg-danger" : used > 0.75 ? "bg-warning" : "grad-accent")}
                            initial={{ width: 0 }}
                            animate={{ width: `${used * 100}%` }}
                            transition={{ duration: 1, ease, delay: 0.15 }}
                          />
                        </div>
                        <div className="mt-2 flex items-center justify-between text-sm">
                          <span className="text-fg-2 tabular">
                            {t("common.free", { v: formatBytes(d.available, lang) })} · {t("common.of", { v: formatBytes(d.total, lang) })}
                          </span>
                          <Button size="sm" variant="subtle" onClick={() => analyze(d.mount)}>
                            {t("storage.analyze")}
                          </Button>
                        </div>
                      </Card>
                    </Item>
                  );
                })}
              </Stagger>
            )}
            <div className="mt-6">
              <Notice icon={<Lock className="size-4" />}>{t("storage.subtitle")}</Notice>
            </div>
          </div>
        )}

        {phase === "scan" && (
          <ScanningView progress={job.progress} onCancel={job.cancel} title={t("storage.analyzing", { path: scanning ?? "" })} hint={t("storage.analyzing.hint")} />
        )}

        {phase === "view" && view && (
          <div>
            <div className="mb-4 flex items-center gap-3">
              <IconButton label={t("common.back")} onClick={() => (view.parent ? nav(view.parent, -1) : setView(null))}>
                <ChevronLeft className="size-4" />
              </IconButton>
              <Breadcrumb view={view} onNav={(p) => nav(p, -1)} />
            </div>

            <Card className="mb-4 p-5">
              <div className="flex items-end justify-between">
                <div>
                  <div className="text-3xl font-semibold tracking-tight tabular">{formatBytes(view.size, lang)}</div>
                  <div className="mt-0.5 text-xs text-fg-3">
                    {t("common.files", { n: formatNumber(view.fileCount, lang) })}
                    {view.inaccessible > 0 && ` · ${t("storage.inaccessible", { n: formatNumber(view.inaccessible, lang) })}`}
                  </div>
                </div>
                <Button size="sm" variant="ghost" icon={<ExternalLink className="size-3.5" />} onClick={() => reveal(view.path)}>
                  {t("common.reveal")}
                </Button>
              </div>
              {/* Bande proportionnelle des plus gros éléments */}
              <div className="mt-4 flex h-3 overflow-hidden rounded-full bg-surface-3">
                {view.entries.slice(0, 8).map((e, i) => (
                  <motion.div
                    key={e.path}
                    title={`${e.name} · ${formatBytes(e.size, lang)}`}
                    initial={{ width: 0 }}
                    animate={{ width: `${(e.size / Math.max(1, view.size)) * 100}%` }}
                    transition={{ duration: 0.8, ease, delay: i * 0.05 }}
                    style={{ background: PALETTE[i % PALETTE.length] }}
                    className="h-full border-r border-surface last:border-r-0"
                  />
                ))}
              </div>
            </Card>

            <AnimatePresence mode="wait" custom={dir}>
              <motion.div
                key={view.path}
                custom={dir}
                initial={{ opacity: 0, x: dir * 28 }}
                animate={{ opacity: 1, x: 0 }}
                exit={{ opacity: 0, x: dir * -28 }}
                transition={{ duration: 0.28, ease }}
              >
                {view.entries.length === 0 ? (
                  <EmptyState icon={<Folder className="size-6" />} title={t("storage.empty")} />
                ) : (
                  <Card className="overflow-hidden">
                    {view.entries.map((e, i) => (
                      <motion.div
                        key={e.path}
                        initial={{ opacity: 0, y: 6 }}
                        animate={{ opacity: 1, y: 0 }}
                        transition={{ delay: Math.min(i, 16) * 0.018, duration: 0.3, ease }}
                        onClick={() => e.isDir && nav(e.path, 1)}
                        className={cx("group flex items-center gap-3.5 px-4 py-2.5", i > 0 && "border-t border-line", e.isDir && "cursor-pointer hover:bg-surface-2")}
                      >
                        <span className="size-2.5 shrink-0 rounded-full" style={{ background: i < 8 ? PALETTE[i % PALETTE.length] : "var(--surface-3)" }} />
                        {e.isDir ? <Folder className="size-[18px] shrink-0 text-accent" /> : <File className="size-[18px] shrink-0 text-fg-3" />}
                        <span className="min-w-0 flex-1 truncate text-sm">{e.name}</span>
                        <div className="hidden w-40 md:block">
                          <div className="h-1.5 overflow-hidden rounded-full bg-surface-3">
                            <motion.div
                              className="h-full rounded-full grad-accent"
                              initial={{ width: 0 }}
                              animate={{ width: `${(e.size / maxEntry) * 100}%` }}
                              transition={{ duration: 0.7, ease, delay: 0.05 + Math.min(i, 16) * 0.02 }}
                            />
                          </div>
                        </div>
                        <span className="w-24 text-right text-sm font-medium tabular">{formatBytes(e.size, lang)}</span>
                        <IconButton
                          label={t("common.reveal")}
                          className="opacity-0 transition-opacity group-hover:opacity-100"
                          onClick={(ev) => {
                            ev.stopPropagation();
                            reveal(e.path);
                          }}
                        >
                          <ExternalLink className="size-3.5" />
                        </IconButton>
                        <ChevronRight className={cx("size-4 text-fg-3", !e.isDir && "invisible")} />
                      </motion.div>
                    ))}
                    {view.otherFilesCount > 0 && (
                      <div className="flex items-center gap-3.5 border-t border-line px-4 py-2.5 text-sm text-fg-3">
                        <span className="size-2.5" />
                        <File className="size-[18px]" />
                        <span className="flex-1">{t("storage.otherFiles", { n: formatNumber(view.otherFilesCount, lang) })}</span>
                        <span className="w-24 text-right tabular">{formatBytes(view.otherFilesBytes, lang)}</span>
                        <span className="w-[52px]" />
                      </div>
                    )}
                  </Card>
                )}
              </motion.div>
            </AnimatePresence>
          </div>
        )}
      </Swap>
    </>
  );
}
