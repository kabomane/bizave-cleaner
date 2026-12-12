// Parcours complet : sélection → analyse (sans suppression) → plan détaillé →
// confirmation explicite → exécution limitée au plan → rapport.
import { AnimatePresence, motion } from "motion/react";
import {
  AlertTriangle,
  Check,
  ChevronDown,
  ChevronRight,
  FolderOpen,
  HardDrive,
  Info,
  MonitorCog,
  RotateCcw,
  ScanSearch,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Trash2,
  Usb,
  X,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, pickFolder } from "../lib/api";
import { CategoryIcon, hueStyle } from "../lib/categories";
import { formatBytes, formatDuration, formatNumber, splitBytes } from "../lib/format";
import { useOnReactivate } from "../lib/page";
import { useApp, useJob } from "../lib/store";
import type { ActionResult, CategoryInfo, DiskInfo, EngineInfo, JobProgress, PlanSummary } from "../lib/types";
import {
  AnimatedNumber,
  Badge,
  Button,
  Card,
  Checkbox,
  cx,
  ease,
  EmptyState,
  ErrorBox,
  Item,
  Modal,
  Notice,
  ProgressBar,
  ScanOrb,
  SectionTitle,
  Segmented,
  SizeBar,
  Skeleton,
  spring,
  Stagger,
  SuccessMark,
  Swap,
} from "./ui";

type Phase = "select" | "scanning" | "results" | "executing" | "report";

/* =========================================================== Plan review */

export interface Review {
  included: Set<string>;
  excluded: Set<string>;
}

export function selectedBytes(plan: PlanSummary, r: Review): number {
  return plan.categories
    .filter((c) => r.included.has(c.id))
    .reduce((a, c) => a + c.totalBytes - c.samples.filter((s) => r.excluded.has(s.path)).reduce((x, s) => x + s.size, 0), 0);
}

export function selectedItems(plan: PlanSummary, r: Review): number {
  return plan.categories
    .filter((c) => r.included.has(c.id))
    .reduce((a, c) => a + c.itemCount - c.samples.filter((s) => r.excluded.has(s.path)).length, 0);
}

export function PlanList({ plan, review, onChange }: { plan: PlanSummary; review: Review; onChange: (r: Review) => void }) {
  const { t, lang, catName } = useApp();
  const [open, setOpen] = useState<string | null>(null);
  const max = Math.max(1, ...plan.categories.map((c) => c.totalBytes));
  const sorted = [...plan.categories].sort((a, b) => b.totalBytes - a.totalBytes);

  const toggleCat = (id: string, v: boolean) => {
    const inc = new Set(review.included);
    v ? inc.add(id) : inc.delete(id);
    onChange({ ...review, included: inc });
  };
  const toggleItem = (path: string, keep: boolean) => {
    const ex = new Set(review.excluded);
    keep ? ex.delete(path) : ex.add(path);
    onChange({ ...review, excluded: ex });
  };

  return (
    <Stagger className="flex flex-col gap-2.5">
      {sorted.map((c, i) => {
        const on = review.included.has(c.id);
        const isOpen = open === c.id;
        const excludedHere = c.samples.filter((s) => review.excluded.has(s.path)).length;
        return (
          <Item key={c.id}>
            <Card className={cx("overflow-hidden transition-opacity", !on && "opacity-55")}>
              <div
                role="button"
                tabIndex={0}
                onClick={() => setOpen(isOpen ? null : c.id)}
                onKeyDown={(e) => e.key === "Enter" && setOpen(isOpen ? null : c.id)}
                className="flex cursor-pointer items-center gap-4 px-4 py-3.5"
              >
                <Checkbox checked={on} onChange={(v) => toggleCat(c.id, v)} disabled={c.itemCount === 0} label={catName(c.id)} />
                <div className="flex size-10 shrink-0 items-center justify-center rounded-xl" style={hueStyle(c.id)}>
                  <CategoryIcon id={c.id} className="size-5" />
                </div>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="truncate font-medium">{catName(c.id)}</span>
                    {c.requiresAdmin && <AdminMark />}
                    {excludedHere > 0 && <Badge tone="neutral">{t("clean.results.excluded", { n: excludedHere })}</Badge>}
                  </div>
                  <div className="mt-2 flex items-center gap-3">
                    <div className="w-full max-w-[280px]">
                      <SizeBar ratio={c.totalBytes / max} delay={0.1 + i * 0.04} />
                    </div>
                    <span className="text-xs whitespace-nowrap text-fg-3">{t("clean.results.items", { n: formatNumber(c.itemCount, lang) })}</span>
                  </div>
                </div>
                <div className="text-right font-semibold tabular">{formatBytes(c.totalBytes, lang)}</div>
                <motion.span animate={{ rotate: isOpen ? 180 : 0 }} transition={spring} className="text-fg-3">
                  <ChevronDown className="size-4" />
                </motion.span>
              </div>
              <AnimatePresence initial={false}>
                {isOpen && (
                  <motion.div
                    initial={{ height: 0, opacity: 0 }}
                    animate={{ height: "auto", opacity: 1 }}
                    exit={{ height: 0, opacity: 0 }}
                    transition={{ duration: 0.3, ease }}
                    className="overflow-hidden"
                  >
                    <div className="border-t border-line bg-surface-2/60 px-4 py-3">
                      <div className="mb-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-fg-3">
                        <span className="font-semibold text-fg-2">{t("clean.results.samples")}</span>
                        <span>{t("clean.results.samplesHint")}</span>
                        {c.skippedRecent > 0 && <span>· {t("clean.results.recent", { n: formatNumber(c.skippedRecent, lang) })}</span>}
                        {c.skippedInaccessible > 0 && <span>· {t("clean.results.inaccessible", { n: c.skippedInaccessible })}</span>}
                      </div>
                      <div className="flex flex-col">
                        {c.samples.map((s, k) => {
                          const keep = !review.excluded.has(s.path);
                          return (
                            <motion.div
                              key={s.path}
                              initial={{ opacity: 0, x: -6 }}
                              animate={{ opacity: 1, x: 0 }}
                              transition={{ delay: k * 0.015 }}
                              className={cx("flex items-center gap-3 rounded-lg px-2 py-1.5 hover:bg-surface-3/60", !keep && "opacity-50")}
                            >
                              <Checkbox checked={keep && on} disabled={!on} onChange={(v) => toggleItem(s.path, v)} label={s.path} />
                              <span className={cx("selectable min-w-0 flex-1 truncate font-mono text-[12px]", !keep && "line-through")} title={s.path}>
                                {s.path}
                              </span>
                              <span className="text-xs text-fg-2 tabular">{formatBytes(s.size, lang)}</span>
                            </motion.div>
                          );
                        })}
                        {c.itemCount > c.samples.length && (
                          <div className="px-2 pt-1 text-xs text-fg-3">{t("clean.results.more", { n: formatNumber(c.itemCount - c.samples.length, lang) })}</div>
                        )}
                      </div>
                    </div>
                  </motion.div>
                )}
              </AnimatePresence>
            </Card>
          </Item>
        );
      })}
    </Stagger>
  );
}

/* ======================================================== Confirmation */

export function ConfirmModal({
  open,
  plan,
  review,
  useTrash,
  setUseTrash,
  onClose,
  onConfirm,
}: {
  open: boolean;
  plan: PlanSummary | null;
  review: Review;
  useTrash: boolean;
  setUseTrash: (v: boolean) => void;
  onClose: () => void;
  onConfirm: () => void;
}) {
  const { t, lang, catName } = useApp();
  if (!plan) return <Modal open={false} onClose={onClose}>{null}</Modal>;
  const cats = plan.categories.filter((c) => review.included.has(c.id));
  const admin = cats.some((c) => c.requiresAdmin);
  const allPermanent = cats.length > 0 && cats.every((c) => c.permanent);
  const somePermanent = cats.filter((c) => c.permanent);
  const forced = !allPermanent && cats.length > 0 && cats.every((c) => c.forceTrash || c.permanent);
  const trash = !allPermanent && (forced || useTrash);
  return (
    <Modal open={open} onClose={onClose} width={540}>
      <div className="p-7">
        <motion.div
          initial={{ scale: 0.6, rotate: -10 }}
          animate={{ scale: 1, rotate: 0 }}
          transition={{ type: "spring", stiffness: 300, damping: 16 }}
          className="mb-4 flex size-12 items-center justify-center rounded-2xl bg-accent-soft text-accent"
        >
          <Trash2 className="size-6" />
        </motion.div>
        <h2 className="font-[family-name:var(--font-display)] text-xl font-semibold">{t("clean.confirm.title")}</h2>
        <p className="mt-2 text-sm text-fg-2">
          {t("clean.confirm.body", {
            n: formatNumber(selectedItems(plan, review), lang),
            c: cats.length,
            v: formatBytes(selectedBytes(plan, review), lang),
          })}
        </p>

        <div className="mt-5 flex flex-wrap gap-1.5">
          {cats.map((c) => (
            <Badge key={c.id} tone="neutral">
              {catName(c.id)}
            </Badge>
          ))}
        </div>

        <div className="mt-6">
          <div className="mb-2 text-[13px] font-semibold">{t("clean.confirm.mode")}</div>
          {allPermanent ? (
            <Notice tone="danger" icon={<AlertTriangle className="size-4" />}>{t("clean.confirm.permanentForced")}</Notice>
          ) : forced ? (
            <Notice icon={<Info className="size-4" />}>{t("clean.confirm.forcedTrash")}</Notice>
          ) : (
            <>
              <Segmented
                value={useTrash ? "trash" : "perm"}
                onChange={(v) => setUseTrash(v === "trash")}
                options={[
                  { value: "trash", label: t("clean.confirm.trash") },
                  { value: "perm", label: t("clean.confirm.permanent") },
                ]}
              />
              <AnimatePresence mode="wait" initial={false}>
                <motion.div key={trash ? "t" : "p"} initial={{ opacity: 0, y: 4 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -4 }} className="mt-3">
                  <Notice tone={trash ? "neutral" : "danger"} icon={trash ? <Info className="size-4" /> : <AlertTriangle className="size-4" />}>
                    {trash ? t("clean.confirm.trashHint") : t("clean.confirm.permanentHint")}
                  </Notice>
                </motion.div>
              </AnimatePresence>
            </>
          )}
        </div>

        <div className="mt-3 flex flex-col gap-2">
          {!allPermanent && somePermanent.length > 0 && (
            <Notice tone="warning" icon={<AlertTriangle className="size-4" />}>
              {t("clean.confirm.permanentSome", { list: somePermanent.map((c) => catName(c.id)).join(", ") })}
            </Notice>
          )}
          {admin && <Notice tone="warning" icon={<ShieldAlert className="size-4" />}>{t("clean.confirm.admin")}</Notice>}
          <Notice icon={<ShieldCheck className="size-4" />}>{t("clean.confirm.revalidate")}</Notice>
        </div>

        <div className="mt-7 flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button variant={trash ? "primary" : "danger"} icon={<Sparkles className="size-4" />} onClick={onConfirm}>
            {t("clean.confirm.go")}
          </Button>
        </div>
      </div>
    </Modal>
  );
}

/* ========================================================= Progress views */

export function ScanningView({ progress, onCancel, title, hint }: { progress: JobProgress | null; onCancel: () => void; title: string; hint: string }) {
  const { t, lang, catName } = useApp();
  const label = progress?.message && !progress.message.includes("\\") && !/^\d+$/.test(progress.message) ? catName(progress.message) : progress?.message;
  return (
    <div className="flex flex-col items-center py-14 text-center">
      <ScanOrb>
        <ScanSearch className="size-9" />
      </ScanOrb>
      <h2 className="mt-8 font-[family-name:var(--font-display)] text-xl font-semibold">{title}</h2>
      <p className="mt-1 text-sm text-fg-2">{hint}</p>
      <div className="mt-6 text-3xl font-semibold tabular">
        <AnimatedNumber value={progress?.bytes ?? 0} format={(v) => formatBytes(v, lang)} />
      </div>
      <div className="mt-1 text-sm text-fg-3 tabular">{t("common.items", { n: formatNumber(progress?.current ?? 0, lang) })}</div>
      <AnimatePresence mode="wait">
        <motion.div
          key={label ?? ""}
          initial={{ opacity: 0, y: 4 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -4 }}
          className="mt-3 h-5 max-w-lg truncate font-mono text-xs text-fg-3"
        >
          {label}
        </motion.div>
      </AnimatePresence>
      <Button className="mt-8" variant="secondary" icon={<X className="size-4" />} onClick={onCancel}>
        {t("common.cancel")}
      </Button>
    </div>
  );
}

export function ExecutingView({ progress, onCancel }: { progress: JobProgress | null; onCancel: () => void }) {
  const { t, lang } = useApp();
  const elevation = progress?.phase === "elevation";
  const ratio = progress && progress.total > 0 ? progress.current / progress.total : 0;
  return (
    <div className="mx-auto flex max-w-md flex-col items-center py-16 text-center">
      <ScanOrb size={140}>
        {elevation ? <ShieldAlert className="size-8" /> : <Sparkles className="size-8" />}
      </ScanOrb>
      <h2 className="mt-8 font-[family-name:var(--font-display)] text-xl font-semibold">
        {elevation ? t("clean.executing.elevation") : t("clean.executing")}
      </h2>
      <div className="mt-6 w-full">
        <ProgressBar value={ratio} indeterminate={elevation || !progress} />
        <div className="mt-2 flex justify-between text-xs text-fg-3 tabular">
          <span>
            {formatNumber(progress?.current ?? 0, lang)} / {formatNumber(progress?.total ?? 0, lang)}
          </span>
          <span>{formatBytes(progress?.bytes ?? 0, lang)}</span>
        </div>
      </div>
      <p className="mt-6 text-xs text-fg-3">{t("clean.executing.hint")}</p>
      <Button className="mt-5" variant="secondary" icon={<X className="size-4" />} onClick={onCancel}>
        {t("common.cancel")}
      </Button>
    </div>
  );
}

export function ReportView({ result, onDone }: { result: ActionResult; onDone: () => void }) {
  const { t, lang } = useApp();
  const [showErrors, setShowErrors] = useState(false);
  const tone = result.status === "completed" ? "success" : result.status === "failed" ? "danger" : "warning";
  const [num, unit] = splitBytes(result.freedBytes, lang);
  const stats = [
    { label: t("clean.report.deleted"), value: formatNumber(result.deleted, lang) },
    { label: t("clean.report.skipped"), value: formatNumber(result.skipped, lang) },
    { label: t("clean.report.failed"), value: formatNumber(result.failed, lang) },
    { label: t("clean.report.duration"), value: formatDuration(result.durationMs, lang) },
  ];
  return (
    <div className="flex flex-col items-center py-10 text-center">
      <SuccessMark tone={tone} />
      <motion.h2 initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: 0.2 }} className="mt-6 font-[family-name:var(--font-display)] text-2xl font-semibold">
        {t(`clean.report.title.${result.status}`)}
      </motion.h2>
      <motion.div initial={{ opacity: 0, scale: 0.9 }} animate={{ opacity: 1, scale: 1 }} transition={{ delay: 0.3, ...spring }} className="mt-4 flex items-baseline gap-2">
        <span className="text-grad text-6xl font-semibold tracking-tight tabular">
          <AnimatedNumber value={result.freedBytes} format={(v) => splitBytes(v, lang)[0]} />
        </span>
        <span className="text-2xl font-semibold text-fg-2">{unit || num}</span>
      </motion.div>
      <div className="mt-1 text-sm text-fg-2">
        {result.trashed ? t("clean.report.trashed") : t("clean.report.freed")} · {t("clean.report.estimated")} {formatBytes(result.estimatedBytes, lang)}
      </div>

      <Stagger className="mt-8 grid w-full max-w-2xl grid-cols-4 gap-3">
        {stats.map((s) => (
          <Item key={s.label}>
            <Card className="px-4 py-3.5">
              <div className="text-xl font-semibold tabular">{s.value}</div>
              <div className="mt-0.5 text-xs text-fg-3">{s.label}</div>
            </Card>
          </Item>
        ))}
      </Stagger>

      {result.errors.length > 0 && (
        <div className="mt-5 w-full max-w-2xl text-left">
          <Button variant="ghost" size="sm" onClick={() => setShowErrors(!showErrors)} icon={<motion.span animate={{ rotate: showErrors ? 180 : 0 }}><ChevronDown className="size-4" /></motion.span>}>
            {t("clean.report.errors")} ({result.errors.length})
          </Button>
          <AnimatePresence>
            {showErrors && (
              <motion.div initial={{ height: 0, opacity: 0 }} animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} className="overflow-hidden">
                <p className="mt-2 mb-2 text-xs text-fg-3">{t("clean.report.errorsHint")}</p>
                <div className="scroll-area max-h-56 rounded-xl border border-line bg-surface-2 p-2">
                  {result.errors.map((e, i) => (
                    <div key={i} className="selectable px-2 py-1.5 text-xs">
                      <div className="truncate font-mono text-fg">{e.path}</div>
                      <div className="text-fg-3">{e.reason}</div>
                    </div>
                  ))}
                </div>
              </motion.div>
            )}
          </AnimatePresence>
        </div>
      )}

      <Button className="mt-8" variant="primary" size="lg" onClick={onDone}>
        {t("common.done")}
      </Button>
    </div>
  );
}

/* ======================================================= Selection UI */

function AdminMark() {
  const { t } = useApp();
  return (
    <span title={t("clean.admin.tooltip")} className="inline-flex text-warning">
      <ShieldAlert className="size-3.5" />
    </span>
  );
}

function CategoryTile({ c, on, onToggle }: { c: CategoryInfo; on: boolean; onToggle: () => void }) {
  const { t, catName } = useApp();
  return (
    <Card
      hover
      onClick={onToggle}
      className={cx("flex h-full cursor-pointer items-start gap-3.5 p-4 transition-colors", on && "border-accent/40 ring-1 ring-accent/25")}
    >
      <div className="flex size-10 shrink-0 items-center justify-center rounded-xl" style={hueStyle(c.id)}>
        <CategoryIcon id={c.id} className="size-5" />
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <span className="truncate font-medium">{catName(c.id)}</span>
          {c.requiresAdmin && <AdminMark />}
        </div>
        <p className="mt-1 line-clamp-2 text-[12.5px] leading-relaxed text-fg-2" title={t(`cat.${c.id}.desc`)}>
          {t(`cat.${c.id}.desc`)}
        </p>
      </div>
      <Checkbox checked={on} onChange={onToggle} label={catName(c.id)} />
    </Card>
  );
}

function CategorySections({
  cats,
  selected,
  setSelected,
  projectRoot,
  setProjectRoot,
  group,
}: {
  cats: CategoryInfo[];
  selected: Set<string>;
  setSelected: (s: Set<string>) => void;
  projectRoot: string | null;
  setProjectRoot: (p: string) => void;
  group: "clean" | "dev";
}) {
  const { t, catName } = useApp();
  const [showHidden, setShowHidden] = useState(false);
  const toggle = (id: string) => {
    const s = new Set(selected);
    s.has(id) ? s.delete(id) : s.add(id);
    setSelected(s);
  };
  const avail = cats.filter((c) => c.available && !c.needsProjectRoot);
  const recommended = avail.filter((c) => c.risk === "low");
  const advanced = avail.filter((c) => c.risk === "medium");
  const projects = cats.find((c) => c.needsProjectRoot && c.available);
  const hidden: { id: string; name: string; reason: string }[] = [
    ...cats.filter((c) => !c.available).map((c) => ({ id: c.id, name: catName(c.id), reason: t(`cat.reason.${c.unavailableReason ?? "not_found"}`) })),
    ...(group === "dev" ? [{ id: "docker", name: t("clean.docker"), reason: t("clean.docker.hint") }] : []),
  ];

  const grid = (list: CategoryInfo[]) => (
    <Stagger className="grid auto-rows-fr grid-cols-2 gap-3">
      {list.map((c) => (
        <Item key={c.id}>
          <CategoryTile c={c} on={selected.has(c.id)} onToggle={() => toggle(c.id)} />
        </Item>
      ))}
    </Stagger>
  );

  return (
    <div className="flex flex-col gap-7">
      {recommended.length > 0 && (
        <section>
          <SectionTitle>{t("clean.section.recommended")}</SectionTitle>
          {grid(recommended)}
        </section>
      )}

      {(advanced.length > 0 || projects) && (
        <section>
          <SectionTitle>{t("clean.section.advanced")}</SectionTitle>
          <p className="-mt-1.5 mb-3 text-[12.5px] text-fg-3">{t(group === "clean" ? "clean.section.advanced.hintClean" : "clean.section.advanced.hint")}</p>
          {advanced.length > 0 && grid(advanced)}
          {projects && (
            <motion.div initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: 0.15, duration: 0.4, ease }} className={advanced.length ? "mt-3" : ""}>
              <Card
                hover
                onClick={() => (projectRoot ? toggle(projects.id) : undefined)}
                className={cx(
                  "flex items-center gap-4 p-4 transition-colors",
                  projectRoot && "cursor-pointer",
                  selected.has(projects.id) && projectRoot && "border-accent/40 ring-1 ring-accent/25",
                )}
              >
                <div className="flex size-10 shrink-0 items-center justify-center rounded-xl" style={hueStyle(projects.id)}>
                  <CategoryIcon id={projects.id} className="size-5" />
                </div>
                <div className="min-w-0 flex-1">
                  <div className="font-medium">{catName(projects.id)}</div>
                  <p className="mt-0.5 truncate text-[12.5px] text-fg-2" title={t("clean.projects.hint")}>
                    {t("clean.projects.hint")}
                  </p>
                  <AnimatePresence>
                    {projectRoot && (
                      <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} className="mt-1.5 flex items-center gap-1.5 overflow-hidden text-[12px] text-fg-2">
                        <FolderOpen className="size-3.5 shrink-0 text-accent" />
                        <span className="selectable truncate font-mono">{projectRoot}</span>
                      </motion.div>
                    )}
                  </AnimatePresence>
                </div>
                <div onClick={(e) => e.stopPropagation()} className="flex shrink-0 items-center gap-3">
                  <Button
                    size="sm"
                    variant={projectRoot ? "ghost" : "subtle"}
                    icon={<FolderOpen className="size-3.5" />}
                    onClick={async () => {
                      const f = await pickFolder();
                      if (f) {
                        setProjectRoot(f);
                        setSelected(new Set([...selected, projects.id]));
                      }
                    }}
                  >
                    {projectRoot ? t("clean.projects.change") : t("clean.projects.pick")}
                  </Button>
                  {projectRoot && <Checkbox checked={selected.has(projects.id)} onChange={() => toggle(projects.id)} label={catName(projects.id)} />}
                </div>
              </Card>
            </motion.div>
          )}
        </section>
      )}

      {hidden.length > 0 && (
        <div>
          <button
            onClick={() => setShowHidden(!showHidden)}
            className="flex items-center gap-1.5 text-[12.5px] text-fg-3 transition-colors hover:text-fg-2 cursor-pointer"
          >
            <motion.span animate={{ rotate: showHidden ? 90 : 0 }} transition={spring}>
              <ChevronRight className="size-3.5" />
            </motion.span>
            {t("clean.hidden.toggle", { n: hidden.length })}
          </button>
          <AnimatePresence initial={false}>
            {showHidden && (
              <motion.ul
                initial={{ height: 0, opacity: 0 }}
                animate={{ height: "auto", opacity: 1 }}
                exit={{ height: 0, opacity: 0 }}
                transition={{ duration: 0.28, ease }}
                className="overflow-hidden pl-5"
              >
                {hidden.map((h) => (
                  <li key={h.id} className="flex items-baseline gap-2 pt-2 text-[12.5px]">
                    <span className="text-fg-2">{h.name}</span>
                    <span className="text-fg-3">— {h.reason}</span>
                  </li>
                ))}
              </motion.ul>
            )}
          </AnimatePresence>
        </div>
      )}
    </div>
  );
}

/* ========================================================== Drive picker */

function DriveIcon({ d, className }: { d: DiskInfo; className?: string }) {
  const I = d.isSystem ? MonitorCog : d.removable ? Usb : HardDrive;
  return <I className={className} strokeWidth={1.9} />;
}

function DriveLine({ d }: { d: DiskInfo }) {
  const { t, lang } = useApp();
  const used = d.total > 0 ? 1 - d.available / d.total : 0;
  return (
    <div className="min-w-0 flex-1 text-left">
      <div className="flex items-center gap-2">
        <span className="font-semibold tabular">{d.mount.replace(/\\$/, "")}</span>
        <span className="truncate text-[13px] text-fg-2">{d.name || t(d.removable ? "clean.drive.removable" : "clean.drive.external")}</span>
        {d.isSystem && <Badge tone="accent">{t("clean.drive.system")}</Badge>}
        {!d.isSystem && d.removable && <Badge>{t("clean.drive.removable")}</Badge>}
      </div>
      <div className="mt-1.5 flex items-center gap-2.5">
        <div className="h-1 w-24 overflow-hidden rounded-full bg-surface-3">
          <motion.div className="h-full rounded-full grad-accent" initial={{ width: 0 }} animate={{ width: `${used * 100}%` }} transition={{ duration: 0.6, ease }} />
        </div>
        <span className="text-[11.5px] text-fg-3">
          {t("clean.drive.free", { v: formatBytes(d.available, lang) })} · {d.fileSystem}
        </span>
      </div>
    </div>
  );
}

/** Sélecteur de disque : carte cliquable qui déplie la liste des disques. */
function DrivePicker({ drives, value, onChange }: { drives: DiskInfo[]; value: string | null; onChange: (mount: string) => void }) {
  const { t } = useApp();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const current = drives.find((d) => d.mount === value) ?? drives[0];

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  if (!current) return <Skeleton className="h-[58px] w-[340px]" />;
  return (
    <div ref={ref} className="relative w-[360px] max-w-full">
      <motion.button
        whileTap={{ scale: 0.985 }}
        onClick={() => setOpen((o) => !o)}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label={t("clean.drive.label")}
        className={cx(
          "flex w-full items-center gap-3 rounded-2xl border bg-surface px-3.5 py-2.5 shadow-card transition-colors cursor-pointer",
          open ? "border-accent/50 ring-1 ring-accent/25" : "border-line-strong hover:border-accent/35",
        )}
      >
        <motion.div
          key={current.mount}
          initial={{ scale: 0.7, rotate: -10, opacity: 0 }}
          animate={{ scale: 1, rotate: 0, opacity: 1 }}
          transition={spring}
          className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-accent-soft text-accent"
        >
          <DriveIcon d={current} className="size-[18px]" />
        </motion.div>
        <DriveLine d={current} />
        <motion.span animate={{ rotate: open ? 180 : 0 }} transition={spring} className="text-fg-3">
          <ChevronDown className="size-4" />
        </motion.span>
      </motion.button>
      <AnimatePresence>
        {open && (
          <motion.ul
            role="listbox"
            initial={{ opacity: 0, y: -6, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -4, scale: 0.98 }}
            transition={{ duration: 0.18, ease }}
            className="absolute top-full left-0 z-30 mt-2 w-full origin-top overflow-hidden rounded-2xl border border-line bg-surface/95 p-1.5 shadow-pop backdrop-blur-xl"
          >
            {drives.map((d, i) => {
              const on = d.mount === current.mount;
              return (
                <motion.li
                  key={d.mount}
                  role="option"
                  aria-selected={on}
                  initial={{ opacity: 0, x: -6 }}
                  animate={{ opacity: 1, x: 0 }}
                  transition={{ delay: i * 0.035, duration: 0.2, ease }}
                >
                  <button
                    onClick={() => {
                      onChange(d.mount);
                      setOpen(false);
                    }}
                    className={cx(
                      "flex w-full items-center gap-3 rounded-xl px-2.5 py-2 transition-colors cursor-pointer",
                      on ? "bg-accent-soft" : "hover:bg-surface-2",
                    )}
                  >
                    <div className={cx("flex size-8 shrink-0 items-center justify-center rounded-lg", on ? "bg-accent text-white" : "bg-surface-3 text-fg-2")}>
                      <DriveIcon d={d} className="size-4" />
                    </div>
                    <DriveLine d={d} />
                    {on && <Check className="size-4 shrink-0 text-accent" />}
                  </button>
                </motion.li>
              );
            })}
          </motion.ul>
        )}
      </AnimatePresence>
    </div>
  );
}

/* =============================================================== Flow */

export function CleanFlow({ group }: { group: "clean" | "dev" }) {
  const { t, lang, settings, toast, errorText, handoffPlan, setHandoffPlan } = useApp();
  const job = useJob();
  const [phase, setPhase] = useState<Phase>("select");
  const [cats, setCats] = useState<CategoryInfo[] | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [projectRoot, setProjectRoot] = useState<string | null>(null);
  const [drives, setDrives] = useState<DiskInfo[]>([]);
  const [drive, setDrive] = useState<string | null>(null);
  const [plan, setPlan] = useState<PlanSummary | null>(null);
  const [review, setReview] = useState<Review>({ included: new Set(), excluded: new Set() });
  const [confirm, setConfirm] = useState(false);
  const [useTrash, setUseTrash] = useState(settings.useTrash);
  const [result, setResult] = useState<ActionResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const planRef = useRef<string | null>(null);
  const [mole, setMole] = useState<EngineInfo | null>(null);
  const [scanEngine, setScanEngine] = useState<"mole" | "native">("native");

  useEffect(() => {
    if (group !== "clean") return;
    api
      .enginesInfo()
      .then((e) => setMole(e.find((x) => x.id === "mole") ?? null))
      .catch(() => {});
  }, [group]);

  // Disque visé : le disque système par défaut, sinon un disque secondaire ou amovible.
  const currentDrive = drives.find((d) => d.mount === drive) ?? drives.find((d) => d.isSystem) ?? null;
  const otherDrive = !!currentDrive && !currentDrive.isSystem;
  const forDrive = useCallback(
    (all: CategoryInfo[], other: boolean) =>
      group !== "clean" ? all : all.filter((c) => (other ? c.driveScoped : !c.otherDrivesOnly)),
    [group],
  );
  const defaults = (list: CategoryInfo[]) =>
    new Set(list.filter((c) => c.available && !c.needsProjectRoot && c.risk === "low" && !c.requiresAdmin).map((c) => c.id));

  const loadDrives = useCallback(() => {
    if (group !== "clean") return;
    api
      .listDrives()
      .then((d) => {
        setDrives(d);
        // Disque retiré entre-temps : retour au disque système.
        setDrive((cur) => (cur && d.some((x) => x.mount === cur) ? cur : d.find((x) => x.isSystem)?.mount ?? d[0]?.mount ?? null));
      })
      .catch(() => {});
  }, [group]);
  useEffect(loadDrives, [loadDrives]);
  useOnReactivate(loadDrives);

  const pickDrive = (mount: string) => {
    if (mount === drive) return;
    const other = !drives.find((d) => d.mount === mount)?.isSystem;
    setDrive(mount);
    setError(null);
    if (cats) setSelected(defaults(forDrive(cats, other)));
  };

  const load = useCallback(() => {
    setLoadError(null);
    api
      .listCategories()
      .then((all) => {
        const mine = all.filter((c) => c.group === group);
        setCats(mine);
        setSelected(defaults(forDrive(mine, false)));
      })
      .catch((e) => setLoadError(errorText(e)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [group, errorText, forDrive]);

  useEffect(load, [load]);
  useEffect(() => setUseTrash(settings.useTrash), [settings.useTrash]);

  // Reprise du plan produit par l'analyse rapide de l'accueil (la page peut déjà être
  // montée : on réagit à chaque nouveau plan transmis).
  useEffect(() => {
    if (group !== "clean" || !handoffPlan) return;
    setHandoffPlan(null);
    if (phase === "scanning" || phase === "executing") {
      // Une opération est en cours ici : elle reste affichée, le plan de l'accueil est abandonné.
      api.discardPlan(handoffPlan.planId).catch(() => {});
      return;
    }
    if (planRef.current && planRef.current !== handoffPlan.planId) api.discardPlan(planRef.current).catch(() => {});
    setResult(null);
    showPlan(handoffPlan);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [handoffPlan]);

  // Un plan non exécuté est abandonné quand on quitte réellement la page
  // (différé pour ignorer le double montage de React en mode strict).
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      setTimeout(() => {
        if (!mounted.current && planRef.current) api.discardPlan(planRef.current).catch(() => {});
      }, 0);
    };
  }, []);

  function showPlan(p: PlanSummary) {
    planRef.current = p.planId;
    setPlan(p);
    setReview({ included: new Set(p.categories.filter((c) => c.itemCount > 0).map((c) => c.id)), excluded: new Set() });
    setPhase("results");
  }

  const startScan = async () => {
    setError(null);
    const ids = [...selected];
    if (ids.includes("dev_projects") && !projectRoot) {
      setError(t("clean.projects.required"));
      return;
    }
    setScanEngine("native");
    setPhase("scanning");
    try {
      const p = await job.run((id) => api.scan(id, { categories: ids, projectRoot, drive: otherDrive ? currentDrive?.mount : null }));
      showPlan(p);
    } catch (e) {
      setPhase("select");
      if ((e as { code?: string })?.code === "cancelled") toast("info", t("err.cancelled"));
      else setError(errorText(e));
    }
  };

  const startMoleScan = async () => {
    setError(null);
    setScanEngine("mole");
    setPhase("scanning");
    try {
      const p = await job.run((id) => api.scan(id, { categories: [], engine: "mole" }));
      showPlan(p);
    } catch (e) {
      setPhase("select");
      if ((e as { code?: string })?.code === "cancelled") toast("info", t("err.cancelled"));
      else setError(errorText(e));
    }
  };

  const moleReady = group === "clean" && !!mole?.available && !otherDrive;

  const execute = async () => {
    if (!plan) return;
    setConfirm(false);
    setPhase("executing");
    try {
      const r = await job.run((id) =>
        api.execute(id, {
          planId: plan.planId,
          categories: [...review.included],
          excludedPaths: [...review.excluded],
          useTrash,
        }),
      );
      planRef.current = null;
      setResult(r);
      setPhase("report");
    } catch (e) {
      planRef.current = null;
      setError(errorText(e));
      setPhase("select");
    }
  };

  const reset = () => {
    if (planRef.current) api.discardPlan(planRef.current).catch(() => {});
    planRef.current = null;
    setPlan(null);
    setResult(null);
    setPhase("select");
  };

  const total = plan ? selectedBytes(plan, review) : 0;
  const shown = useMemo(() => (cats ? forDrive(cats, otherDrive) : null), [cats, forDrive, otherDrive]);
  const available = useMemo(() => (shown ?? []).filter((c) => c.available), [shown]);

  return (
    <>
      <Swap id={phase}>
        {phase === "select" && (
          <div>
            {loadError && <ErrorBox text={loadError} onRetry={load} retryLabel={t("common.retry")} />}
            <AnimatePresence initial={false}>
              {moleReady && (
                <motion.div
                  initial={{ opacity: 0, y: 12, height: 0 }}
                  animate={{ opacity: 1, y: 0, height: "auto" }}
                  transition={{ duration: 0.45, ease }}
                  className="overflow-hidden"
                >
                  <Card className="relative mb-8 overflow-hidden p-6">
                    <div className="pointer-events-none absolute -top-24 -right-16 size-64 rounded-full grad-accent opacity-[0.13] blur-3xl" />
                    <div className="relative flex items-center gap-5">
                      <motion.div
                        initial={{ scale: 0.7, rotate: -8 }}
                        animate={{ scale: 1, rotate: 0 }}
                        transition={{ type: "spring", stiffness: 260, damping: 15, delay: 0.1 }}
                        className="flex size-12 shrink-0 items-center justify-center rounded-2xl grad-accent text-white shadow-card"
                      >
                        <Sparkles className="size-6" />
                      </motion.div>
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="font-semibold">{t("clean.mole.title")}</span>
                          <Badge tone="accent">Mole {mole?.version}</Badge>
                        </div>
                        <p className="mt-1 text-[13px] leading-relaxed text-fg-2">{t("clean.mole.desc")}</p>
                      </div>
                      <Button variant="primary" size="lg" icon={<ScanSearch className="size-[18px]" />} onClick={startMoleScan}>
                        {t("clean.mole.go")}
                      </Button>
                    </div>
                  </Card>
                </motion.div>
              )}
            </AnimatePresence>
            {moleReady && (
              <div className="mb-1">
                <SectionTitle>{t("clean.native.title")}</SectionTitle>
                <p className="-mt-1.5 mb-3 text-[12.5px] text-fg-3">{t("clean.native.hint")}</p>
              </div>
            )}
            <div className="relative z-20 mb-4 flex flex-wrap items-center justify-between gap-3">
              {group === "clean" ? <DrivePicker drives={drives} value={currentDrive?.mount ?? null} onChange={pickDrive} /> : <span />}
              <div className="flex items-center gap-1">
                <Button size="sm" variant="ghost" onClick={() => setSelected(new Set(available.map((c) => c.id)))}>
                  {t("common.selectAll")}
                </Button>
                <Button size="sm" variant="ghost" onClick={() => setSelected(new Set())}>
                  {t("common.selectNone")}
                </Button>
              </div>
            </div>

            <AnimatePresence initial={false}>
              {otherDrive && (
                <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} exit={{ opacity: 0, height: 0 }} transition={{ duration: 0.25, ease }} className="overflow-hidden">
                  <div className="mb-5">
                    <Notice icon={<Info className="size-4" />}>{t("clean.drive.otherHint")}</Notice>
                  </div>
                </motion.div>
              )}
            </AnimatePresence>

            {!shown ? (
              <div className="grid auto-rows-fr grid-cols-2 gap-3">
                {Array.from({ length: 6 }).map((_, i) => (
                  <Skeleton key={i} className="h-[96px]" />
                ))}
              </div>
            ) : (
              <CategorySections
                key={otherDrive ? "other" : "system"}
                cats={shown}
                selected={selected}
                setSelected={setSelected}
                projectRoot={projectRoot}
                setProjectRoot={setProjectRoot}
                group={group}
              />
            )}

            {error && (
              <div className="mt-4">
                <ErrorBox text={error} />
              </div>
            )}

            <motion.div
              initial={{ opacity: 0, y: 16 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.25, ...spring }}
              className="sticky bottom-0 mt-6 flex items-center justify-between rounded-2xl border border-line bg-surface/85 px-5 py-3.5 shadow-pop backdrop-blur-xl"
            >
              <span className="flex items-center gap-2 text-[13px] text-fg-2">
                <ShieldCheck className="size-4 text-success" />
                {t("clean.noDelete")}
              </span>
              <Button variant="primary" size="lg" icon={<ScanSearch className="size-[18px]" />} disabled={selected.size === 0} onClick={startScan}>
                {t("clean.analyzeSelected", { n: selected.size })}
              </Button>
            </motion.div>
          </div>
        )}

        {phase === "scanning" && (
          <ScanningView
            progress={job.progress}
            onCancel={job.cancel}
            title={scanEngine === "mole" ? t("clean.mole.scanning") : t("clean.scanning")}
            hint={scanEngine === "mole" ? t("clean.mole.scanning.hint") : t("clean.scanning.hint")}
          />
        )}

        {phase === "results" && plan && (
          <div>
            <Card className="relative mb-5 overflow-hidden p-6">
              <div className="pointer-events-none absolute -top-24 -right-20 size-64 rounded-full grad-accent opacity-[0.12] blur-3xl" />
              <div className="relative flex items-center justify-between gap-6">
                <div>
                  <div className="text-[13px] font-medium text-fg-2">{t("clean.results")}</div>
                  <div className="mt-1 flex items-baseline gap-2">
                    <span className="text-grad text-5xl font-semibold tracking-tight">
                      <AnimatedNumber value={total} format={(v) => splitBytes(v, lang)[0]} />
                    </span>
                    <span className="text-xl font-semibold text-fg-2">{splitBytes(total, lang)[1]}</span>
                  </div>
                  <div className="mt-1 text-sm text-fg-3">
                    {t("clean.results.total")} · {t("common.items", { n: formatNumber(selectedItems(plan, review), lang) })}
                    {plan.engine === "mole" && <> · {t("clean.mole.by")}</>}
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <Button variant="ghost" icon={<RotateCcw className="size-4" />} onClick={reset}>
                    {t("clean.newScan")}
                  </Button>
                  <Button variant="primary" size="lg" icon={<Sparkles className="size-[18px]" />} disabled={total <= 0 || review.included.size === 0} onClick={() => setConfirm(true)}>
                    {t("clean.cleanBtn", { v: formatBytes(total, lang) })}
                  </Button>
                </div>
              </div>
            </Card>
            {plan.totalItems === 0 ? (
              <EmptyState icon={<Sparkles className="size-6" />} title={t("clean.results.empty")} />
            ) : (
              <PlanList plan={plan} review={review} onChange={setReview} />
            )}
          </div>
        )}

        {phase === "executing" && <ExecutingView progress={job.progress} onCancel={job.cancel} />}

        {phase === "report" && result && <ReportView result={result} onDone={reset} />}
      </Swap>

      <ConfirmModal open={confirm} plan={plan} review={review} useTrash={useTrash} setUseTrash={setUseTrash} onClose={() => setConfirm(false)} onConfirm={execute} />
    </>
  );
}
