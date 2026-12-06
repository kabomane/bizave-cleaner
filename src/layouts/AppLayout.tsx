import { AnimatePresence, motion } from "motion/react";
import {
  AppWindow,
  ArrowDownToLine,
  CheckCircle2,
  Code2,
  Cpu,
  HardDrive,
  History,
  House,
  Info,
  Settings2,
  ShieldCheck,
  Sparkles,
  XCircle,
} from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { isDesktop } from "../lib/api";
import { PageActiveContext } from "../lib/page";
import { useApp, type Page } from "../lib/store";
import { cx, ease, spring } from "../components/ui";

const NAV: { id: Page; icon: typeof House; key: string }[] = [
  { id: "home", icon: House, key: "nav.home" },
  { id: "clean", icon: Sparkles, key: "nav.clean" },
  { id: "apps", icon: AppWindow, key: "nav.apps" },
  { id: "storage", icon: HardDrive, key: "nav.storage" },
  { id: "system", icon: Cpu, key: "nav.system" },
  { id: "dev", icon: Code2, key: "nav.dev" },
  { id: "history", icon: History, key: "nav.history" },
];

function NavButton({ id, icon: Icon, label }: { id: Page; icon: typeof House; label: string }) {
  const { page, go } = useApp();
  const active = page === id;
  return (
    <motion.button
      onClick={() => go(id)}
      whileTap={{ scale: 0.97 }}
      className={cx(
        "group relative flex h-10 w-full items-center gap-3 rounded-xl px-3 text-[13.5px] font-medium transition-colors cursor-pointer",
        active ? "text-fg" : "text-fg-2 hover:text-fg",
      )}
      aria-current={active ? "page" : undefined}
    >
      {active && (
        <motion.span
          layoutId="nav-active"
          transition={spring}
          className="absolute inset-0 rounded-xl border border-line bg-surface shadow-card"
        />
      )}
      {!active && <span className="absolute inset-0 rounded-xl bg-surface-3/0 transition-colors group-hover:bg-surface-3/60" />}
      <motion.span className="relative" animate={{ scale: active ? 1.08 : 1, rotate: active ? -4 : 0 }} transition={spring}>
        <Icon className={cx("size-[18px] transition-colors", active ? "text-accent" : "")} strokeWidth={2} />
      </motion.span>
      <span className="relative">{label}</span>
      {active && (
        <motion.span layoutId="nav-dot" transition={spring} className="relative ml-auto size-1.5 rounded-full grad-accent" />
      )}
    </motion.button>
  );
}

function UpdateNotice() {
  const { t, updates, go } = useApp();
  const n = updates ? Number(updates.app.updateAvailable) + Number(updates.mole.updateAvailable) : 0;
  return (
    <AnimatePresence>
      {n > 0 && (
        <motion.button
          initial={{ opacity: 0, y: 10, scale: 0.96 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: 6, scale: 0.96 }}
          whileHover={{ y: -1 }}
          whileTap={{ scale: 0.97 }}
          transition={spring}
          onClick={() => go("settings")}
          className="relative mx-1 mb-1 flex items-center gap-2.5 overflow-hidden rounded-xl border border-accent/30 bg-accent-soft px-3 py-2.5 text-left cursor-pointer"
        >
          <motion.span
            className="flex size-7 shrink-0 items-center justify-center rounded-lg grad-accent text-white"
            animate={{ y: [0, -2, 0] }}
            transition={{ repeat: Infinity, duration: 2.2, ease: "easeInOut" }}
          >
            <ArrowDownToLine className="size-3.5" />
          </motion.span>
          <span className="min-w-0 leading-tight">
            <span className="block text-[12.5px] font-semibold text-fg">{t("updates.sidebar")}</span>
            <span className="block truncate text-[11px] text-fg-2">
              {[updates?.app.updateAvailable && `Bizave ${updates.app.latest?.version}`, updates?.mole.updateAvailable && `Mole ${updates.mole.latest?.version}`]
                .filter(Boolean)
                .join(" · ")}
            </span>
          </span>
        </motion.button>
      )}
    </AnimatePresence>
  );
}

function Sidebar() {
  const { t, info } = useApp();
  return (
    <aside className="relative z-10 flex w-[232px] shrink-0 flex-col border-r border-line bg-[var(--sidebar)] px-3 pt-5 pb-3 backdrop-blur-2xl">
      <motion.div
        initial={{ opacity: 0, x: -10 }}
        animate={{ opacity: 1, x: 0 }}
        transition={{ duration: 0.5, ease }}
        className="mb-6 flex items-center gap-2.5 px-2"
      >
        <motion.img
          src="/logo.svg"
          alt=""
          className="size-9 rounded-[11px] shadow-[0_6px_16px_-6px_var(--accent)]"
          whileHover={{ rotate: 12, scale: 1.06 }}
          transition={spring}
        />
        <div className="leading-tight">
          <div className="font-[family-name:var(--font-display)] text-[15px] font-semibold tracking-tight">Bizave</div>
          <div className="text-[11px] font-medium text-fg-3">Cleaner</div>
        </div>
      </motion.div>

      <nav className="flex flex-col gap-0.5">
        {NAV.map((n, i) => (
          <motion.div key={n.id} initial={{ opacity: 0, x: -8 }} animate={{ opacity: 1, x: 0 }} transition={{ delay: 0.05 + i * 0.035, duration: 0.4, ease }}>
            <NavButton id={n.id} icon={n.icon} label={t(n.key)} />
          </motion.div>
        ))}
      </nav>

      <div className="mt-auto flex flex-col gap-2">
        {info?.elevated && (
          <div className="mx-2 flex items-center gap-2 text-[11px] font-medium text-warning">
            <ShieldCheck className="size-3.5" />
            {t("settings.elevated")}
          </div>
        )}
        <UpdateNotice />
        <NavButton id="settings" icon={Settings2} label={t("nav.settings")} />
        <div className="flex items-center gap-2 px-3 pt-1 text-[11px] text-fg-3">
          <motion.span
            className="size-1.5 rounded-full bg-success"
            animate={{ opacity: [1, 0.35, 1] }}
            transition={{ repeat: Infinity, duration: 2.4 }}
          />
          <span>
            v{info?.version ?? "0.1.0"} · {isDesktop ? "local" : "aperçu"}
          </span>
        </div>
      </div>
    </aside>
  );
}

function Toasts() {
  const { toasts, dismissToast } = useApp();
  return (
    <div className="pointer-events-none fixed right-5 bottom-5 z-[60] flex w-[340px] flex-col gap-2">
      <AnimatePresence initial={false}>
        {toasts.map((x) => (
          <motion.button
            key={x.id}
            layout
            onClick={() => dismissToast(x.id)}
            initial={{ opacity: 0, y: 24, scale: 0.92 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, x: 60, scale: 0.95 }}
            transition={spring}
            className="pointer-events-auto flex items-start gap-3 rounded-2xl border border-line bg-surface/95 px-4 py-3 text-left text-sm shadow-pop backdrop-blur-xl cursor-pointer"
          >
            {x.kind === "success" ? (
              <CheckCircle2 className="mt-0.5 size-4 shrink-0 text-success" />
            ) : x.kind === "error" ? (
              <XCircle className="mt-0.5 size-4 shrink-0 text-danger" />
            ) : (
              <Info className="mt-0.5 size-4 shrink-0 text-accent" />
            )}
            <span>{x.text}</span>
          </motion.button>
        ))}
      </AnimatePresence>
    </div>
  );
}

const pageVariants = {
  enter: { opacity: 0 },
  // Images clés explicites : l'entrée part toujours de la même pose, que la page soit
  // nouvelle ou qu'elle redevienne visible.
  center: (d: number) => ({
    opacity: [0, 1],
    y: [d * 18, 0],
    scale: [0.992, 1],
    filter: ["blur(8px)", "blur(0px)"],
    transition: { duration: 0.34, ease },
    transitionEnd: { filter: "none" },
  }),
  hidden: { opacity: 0, transition: { duration: 0 } },
};

export function AppLayout({ pages }: { pages: Record<Page, ReactNode> }) {
  const { page, direction, t } = useApp();
  const [visited, setVisited] = useState<Page[]>([page]);
  const scrollRef = useRef<HTMLDivElement>(null);
  const scrollPos = useRef<Partial<Record<Page, number>>>({});

  useEffect(() => setVisited((v) => (v.includes(page) ? v : [...v, page])), [page]);

  // Chaque page retrouve sa position de défilement.
  useLayoutEffect(() => {
    if (scrollRef.current) scrollRef.current.scrollTop = scrollPos.current[page] ?? 0;
  }, [page]);

  const shown = visited.includes(page) ? visited : [...visited, page];
  return (
    <div className="flex h-full">
      <Sidebar />
      <main className="relative flex min-w-0 flex-1 flex-col">
        {!isDesktop && (
          <motion.div
            initial={{ y: -30, opacity: 0 }}
            animate={{ y: 0, opacity: 1 }}
            transition={{ delay: 0.4, ...spring }}
            className="flex items-center justify-center gap-2 border-b border-warning/20 bg-warning-soft px-4 py-1.5 text-xs font-medium text-warning"
          >
            <Info className="size-3.5" />
            {t("demo.banner")}
          </motion.div>
        )}
        <div
          ref={scrollRef}
          className="scroll-area relative flex-1"
          onScroll={(e) => (scrollPos.current[page] = e.currentTarget.scrollTop)}
        >
          {shown.map((id) => {
            const active = id === page;
            return (
              <PageActiveContext.Provider key={id} value={active}>
                <motion.div
                  custom={direction}
                  variants={pageVariants}
                  initial="enter"
                  animate={active ? "center" : "hidden"}
                  style={{ display: active ? undefined : "none" }}
                  aria-hidden={!active}
                  className="mx-auto w-full max-w-[1120px] px-9 pt-8 pb-14"
                >
                  {pages[id]}
                </motion.div>
              </PageActiveContext.Provider>
            );
          })}
        </div>
      </main>
      <Toasts />
    </div>
  );
}
