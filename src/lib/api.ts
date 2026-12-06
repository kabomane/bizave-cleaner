// Accès typé au Core Rust via l'IPC Tauri. Hors de l'application de bureau (navigateur),
// un backend simulé clairement signalé permet de prévisualiser l'interface.
import type {
  ActionResult,
  AppEntry,
  AppError,
  AppInfo,
  CategoryInfo,
  DiskInfo,
  EngineInfo,
  ExecuteRequest,
  JobProgress,
  MolePreview,
  NodeView,
  Operation,
  PlanSummary,
  Profile,
  ScanRequest,
  Settings,
  SystemSnapshot,
  UninstallOutcome,
  UpdateStatus,
} from "./types";

export const isDesktop = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;

let invokeImpl: Invoke | null = null;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!invokeImpl) {
    if (isDesktop) {
      const core = await import("@tauri-apps/api/core");
      invokeImpl = core.invoke as Invoke;
    } else {
      const mock = await import("./mock");
      invokeImpl = mock.mockInvoke as Invoke;
    }
  }
  return invokeImpl<T>(cmd, args);
}

export function isAppError(e: unknown): e is AppError {
  return typeof e === "object" && e !== null && "code" in e && "message" in e;
}

export async function onProgress(cb: (p: JobProgress) => void): Promise<() => void> {
  if (isDesktop) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen<JobProgress>("job://progress", (e) => cb(e.payload));
  }
  const mock = await import("./mock");
  return mock.mockListen(cb);
}

export async function pickFolder(): Promise<string | null> {
  if (isDesktop) {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const r = await open({ directory: true, multiple: false });
    return typeof r === "string" ? r : null;
  }
  return "C:\\Users\\demo\\Projects";
}

export const api = {
  appInfo: () => call<AppInfo>("app_info"),
  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<Settings>("save_settings", { settings }),
  cancelJob: (jobId: string) => call<boolean>("cancel_job", { jobId }),

  listCategories: () => call<CategoryInfo[]>("list_categories"),
  scan: (jobId: string, request: ScanRequest) => call<PlanSummary>("scan", { jobId, request }),
  discardPlan: (planId: string) => call<void>("discard_plan", { planId }),
  execute: (jobId: string, request: ExecuteRequest) => call<ActionResult>("execute", { jobId, request }),

  listProfiles: () => call<Profile[]>("list_profiles"),
  saveProfile: (name: string, group: string, categories: string[]) =>
    call<number>("save_profile", { name, group, categories }),
  deleteProfile: (id: number) => call<void>("delete_profile", { id }),
  listHistory: (limit?: number) => call<Operation[]>("list_history", { limit }),
  clearHistory: () => call<void>("clear_history"),

  listApps: () => call<AppEntry[]>("list_apps"),
  uninstallApp: (id: string, name: string) => call<UninstallOutcome>("uninstall_app", { id, name }),
  scanLeftovers: (jobId: string, name: string, publisher: string | null, installLocation: string | null) =>
    call<PlanSummary>("scan_leftovers", { jobId, name, publisher, installLocation }),

  listDrives: () => call<DiskInfo[]>("list_drives"),
  analyzePath: (jobId: string, path: string) => call<NodeView>("analyze_path", { jobId, path }),
  analysisView: (analysisId: string, path: string | null) => call<NodeView>("analysis_view", { analysisId, path }),
  revealPath: (path: string) => call<void>("reveal_path", { path }),

  systemSnapshot: (processes = false) => call<SystemSnapshot>("system_snapshot", { processes }),
  runMaintenance: (action: string) => call<string>("run_maintenance", { action }),

  enginesInfo: () => call<EngineInfo[]>("engines_info"),
  molePreview: (jobId: string) => call<MolePreview>("mole_preview", { jobId }),

  checkUpdates: () => call<UpdateStatus>("check_updates"),
  updateMole: (jobId: string) => call<string>("update_mole", { jobId }),
  updateApp: (jobId: string) => call<void>("update_app", { jobId }),
};
