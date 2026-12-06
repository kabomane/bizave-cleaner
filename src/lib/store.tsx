import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api, isAppError, onProgress } from "./api";
import { translate, type Key, type Lang } from "./i18n";
import { uid } from "./format";
import { categoryName } from "./categories";
import type { AppInfo, JobProgress, PlanSummary, Settings, UpdateStatus } from "./types";

export type Page = "home" | "clean" | "apps" | "storage" | "system" | "dev" | "history" | "settings";

export interface Toast {
  id: string;
  kind: "success" | "error" | "info";
  text: string;
}

interface Ctx {
  page: Page;
  direction: number;
  go: (p: Page) => void;
  settings: Settings;
  updateSettings: (patch: Partial<Settings>) => Promise<void>;
  lang: Lang;
  t: (k: Key | string, vars?: Record<string, string | number>) => string;
  info: AppInfo | null;
  dark: boolean;
  toast: (kind: Toast["kind"], text: string) => void;
  toasts: Toast[];
  dismissToast: (id: string) => void;
  /** Plan produit par l'analyse rapide de l'accueil, repris par la page Nettoyage. */
  handoffPlan: PlanSummary | null;
  setHandoffPlan: (p: PlanSummary | null) => void;
  errorText: (e: unknown) => string;
  /** Nom affichable d'une catégorie (moteur natif ou groupe Mole). */
  catName: (id: string) => string;
  /** Dernier résultat de la recherche de mises à jour (GitHub). */
  updates: UpdateStatus | null;
  checkingUpdates: boolean;
  checkUpdates: () => Promise<UpdateStatus | null>;
}

const AppCtx = createContext<Ctx | null>(null);

const ORDER: Page[] = ["home", "clean", "apps", "storage", "system", "dev", "history", "settings"];

const DEFAULT_SETTINGS: Settings = {
  language: "fr",
  theme: "system",
  exclusions: [],
  useTrash: true,
  reduceMotion: false,
  allowLocalMole: false,
  checkUpdates: true,
};

export function AppProvider({ children }: { children: ReactNode }) {
  const [page, setPage] = useState<Page>("home");
  const [direction, setDirection] = useState(1);
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [handoffPlan, setHandoffPlan] = useState<PlanSummary | null>(null);
  const [updates, setUpdates] = useState<UpdateStatus | null>(null);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [systemDark, setSystemDark] = useState(() => window.matchMedia("(prefers-color-scheme: dark)").matches);

  useEffect(() => {
    api
      .getSettings()
      .then((s) => {
        setSettings({ ...DEFAULT_SETTINGS, ...s });
        // Vérification discrète au démarrage, si l'utilisateur l'autorise.
        if (s.checkUpdates !== false) {
          api
            .checkUpdates()
            .then(setUpdates)
            .catch(() => {});
        }
      })
      .catch(() => {});
    api.appInfo().then(setInfo).catch(() => {});
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const h = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    mq.addEventListener("change", h);
    return () => mq.removeEventListener("change", h);
  }, []);

  const dark = settings.theme === "dark" || (settings.theme === "system" && systemDark);
  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    document.documentElement.lang = settings.language;
  }, [dark, settings.language]);

  const lang = settings.language;
  const t = useCallback((k: Key | string, vars?: Record<string, string | number>) => translate(lang, k, vars), [lang]);

  const go = useCallback(
    (p: Page) => {
      setPage((cur) => {
        setDirection(ORDER.indexOf(p) >= ORDER.indexOf(cur) ? 1 : -1);
        return p;
      });
    },
    [],
  );

  const dismissToast = useCallback((id: string) => setToasts((ts) => ts.filter((x) => x.id !== id)), []);
  const toast = useCallback(
    (kind: Toast["kind"], text: string) => {
      const id = uid();
      setToasts((ts) => [...ts.slice(-3), { id, kind, text }]);
      setTimeout(() => dismissToast(id), 4200);
    },
    [dismissToast],
  );

  const updateSettings = useCallback(
    async (patch: Partial<Settings>) => {
      const next = { ...settings, ...patch };
      setSettings(next);
      try {
        setSettings(await api.saveSettings(next));
      } catch {
        /* l'état local reste appliqué */
      }
    },
    [settings],
  );

  const errorText = useCallback(
    (e: unknown) => {
      if (isAppError(e)) {
        const k = `err.${e.code}`;
        const tr = t(k);
        return tr === k ? e.message : tr;
      }
      return e instanceof Error ? e.message : String(e ?? t("common.error"));
    },
    [t],
  );

  const catName = useCallback((id: string) => categoryName(id, lang, t), [lang, t]);

  const checkUpdates = useCallback(async () => {
    setCheckingUpdates(true);
    try {
      const u = await api.checkUpdates();
      setUpdates(u);
      return u;
    } finally {
      setCheckingUpdates(false);
    }
  }, []);

  const value = useMemo<Ctx>(
    () => ({
      page,
      direction,
      go,
      settings,
      updateSettings,
      lang,
      t,
      info,
      dark,
      toast,
      toasts,
      dismissToast,
      handoffPlan,
      setHandoffPlan,
      errorText,
      catName,
      updates,
      checkingUpdates,
      checkUpdates,
    }),
    [page, direction, go, settings, updateSettings, lang, t, info, dark, toast, toasts, dismissToast, handoffPlan, errorText, catName, updates, checkingUpdates, checkUpdates],
  );

  return <AppCtx.Provider value={value}>{children}</AppCtx.Provider>;
}

export function useApp(): Ctx {
  const c = useContext(AppCtx);
  if (!c) throw new Error("AppProvider manquant");
  return c;
}

/** Suit la progression d'une tâche du Core et permet de l'annuler. */
export function useJob() {
  const [progress, setProgress] = useState<JobProgress | null>(null);
  const [running, setRunning] = useState(false);
  const jobRef = useRef<string | null>(null);

  useEffect(() => {
    let off: (() => void) | undefined;
    onProgress((p) => {
      if (p.jobId === jobRef.current) setProgress(p);
    }).then((f) => (off = f));
    return () => off?.();
  }, []);

  const run = useCallback(async <T,>(fn: (jobId: string) => Promise<T>): Promise<T> => {
    const id = uid();
    jobRef.current = id;
    setProgress(null);
    setRunning(true);
    try {
      return await fn(id);
    } finally {
      setRunning(false);
    }
  }, []);

  const cancel = useCallback(() => {
    if (jobRef.current) api.cancelJob(jobRef.current).catch(() => {});
  }, []);

  return { progress, running, run, cancel };
}
