// Backend simulé pour le mode aperçu (navigateur). Aucune action réelle n'est effectuée.
import type {
  ActionResult,
  AppEntry,
  CategoryInfo,
  CategorySummary,
  DiskInfo,
  EngineInfo,
  ExecuteRequest,
  JobProgress,
  NodeView,
  Operation,
  PlanSummary,
  Profile,
  ScanRequest,
  Settings,
  SystemSnapshot,
} from "./types";

const GB = 1024 ** 3;
const MB = 1024 ** 2;
const listeners = new Set<(p: JobProgress) => void>();
const cancelled = new Set<string>();
const plans = new Map<string, PlanSummary>();
let history: Operation[] = [
  {
    id: 1,
    kind: "clean",
    title: "",
    status: "completed",
    engine: "native",
    startedAt: Date.now() / 1000 - 86400 * 2,
    finishedAt: Date.now() / 1000 - 86400 * 2 + 14,
    estimatedBytes: 2.4 * GB,
    freedBytes: 2.1 * GB,
    deleted: 18234,
    skipped: 312,
    failed: 27,
    trashed: true,
    details: { categories: ["user_temp", "browser_cache"], errors: [] },
  },
];
let profiles: Profile[] = [];
let settings: Settings = JSON.parse(localStorage.getItem("bizave.settings") || "null") ?? {
  language: "fr",
  theme: "system",
  exclusions: [],
  useTrash: true,
  reduceMotion: false,
  allowLocalMole: false,
  checkUpdates: true,
};
settings = { ...settings, checkUpdates: settings.checkUpdates ?? true };
let moleVersion = "1.47.0";

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const emit = (p: JobProgress) => listeners.forEach((l) => l(p));
const rnd = (a: number, b: number) => a + Math.random() * (b - a);

const cat = (id: string, group: "clean" | "dev", extra: Partial<CategoryInfo> = {}): CategoryInfo => ({
  id,
  group,
  risk: "low",
  requiresAdmin: false,
  available: true,
  unavailableReason: null,
  roots: [`C:\\Users\\demo\\AppData\\Local\\${id}`],
  needsProjectRoot: false,
  minAgeHours: 0,
  engine: "native",
  driveScoped: false,
  otherDrivesOnly: false,
  ...extra,
});

const categories: CategoryInfo[] = [
  cat("user_temp", "clean", { minAgeHours: 24 }),
  cat("windows_temp", "clean", { requiresAdmin: true, minAgeHours: 24 }),
  cat("browser_cache", "clean"),
  cat("shader_cache", "clean"),
  cat("crash_reports", "clean"),
  cat("windows_update_cache", "clean", { requiresAdmin: true, risk: "medium", minAgeHours: 72 }),
  cat("recycle_bin", "clean", { risk: "medium", driveScoped: true, roots: [] }),
  cat("drive_mac_junk", "clean", { driveScoped: true, otherDrivesOnly: true, roots: [] }),
  cat("drive_thumbs", "clean", { driveScoped: true, otherDrivesOnly: true, roots: [] }),
  cat("drive_chkdsk", "clean", { risk: "medium", driveScoped: true, otherDrivesOnly: true, roots: [] }),
  cat("dev_npm", "dev"),
  cat("dev_yarn", "dev", { available: false, unavailableReason: "not_found", roots: [] }),
  cat("dev_pip", "dev"),
  cat("dev_go", "dev", { available: false, unavailableReason: "not_found", roots: [] }),
  cat("dev_nuget", "dev"),
  cat("dev_cargo", "dev"),
  cat("dev_gradle", "dev", { risk: "medium" }),
  cat("dev_vscode", "dev"),
  cat("dev_projects", "dev", { needsProjectRoot: true, risk: "medium", roots: [] }),
];

async function job(jobId: string, phase: string, steps: number, ms: number, bytes: number) {
  for (let i = 0; i <= steps; i++) {
    if (cancelled.has(jobId)) throw { code: "cancelled", message: "Opération annulée" };
    emit({ jobId, phase, current: Math.round((i / steps) * 4000), total: phase === "execute" ? 4000 : 0, bytes: (bytes * i) / steps, message: null });
    await sleep(ms / steps);
  }
}

function makeSummary(ids: string[], kind: string, projectRoot?: string | null): PlanSummary {
  const cats: CategorySummary[] = ids.map((id) => {
    const size = id === "dev_projects" ? rnd(1.5, 6) * GB : rnd(20, 900) * MB;
    const isDir = id === "dev_projects" || id === "app_leftovers";
    const n = isDir ? 6 : Math.round(rnd(80, 4000));
    const base = projectRoot ?? `C:\\Users\\demo\\AppData\\Local\\${id}`;
    const samples = Array.from({ length: Math.min(n, 12) }, (_, i) => ({
      path: isDir
        ? `${base}\\${["web-app", "api", "site", "tools", "bot", "docs"][i % 6]}\\${["node_modules", "target", ".next"][i % 3]}`
        : `${base}\\${Math.random().toString(36).slice(2, 10)}.${["tmp", "cache", "dat", "log"][i % 4]}`,
      size: size / (i + 2),
      isDir,
    }));
    return {
      id,
      requiresAdmin: categories.find((c) => c.id === id)?.requiresAdmin ?? false,
      totalBytes: Math.round(size),
      itemCount: n,
      skippedRecent: Math.round(rnd(0, 40)),
      skippedInaccessible: Math.round(rnd(0, 3)),
      forceTrash: id === "app_leftovers",
      permanent: id === "recycle_bin" || id.startsWith("drive_"),
      samples,
    };
  });
  return {
    planId: Math.random().toString(36).slice(2),
    schemaVersion: 1,
    engine: "native",
    kind,
    createdAt: Date.now() / 1000,
    totalBytes: cats.reduce((a, c) => a + c.totalBytes, 0),
    totalItems: cats.reduce((a, c) => a + c.itemCount, 0),
    categories: cats,
  };
}

const MOLE_GROUPS: [string, number, number, boolean][] = [
  ["User temp files (>7d old)", 145, 58.2, false],
  ["Error reports", 9, 163, true],
  ["Old log files", 9, 11.2, false],
  ["Edge Cache", 2, 7.2, true],
  ["Edge Code Cache", 2, 13.8, true],
  ["VS Code cache", 19, 1340, true],
  ["NuGet HTTP cache", 1, 34.9, true],
  ["Cargo registry cache", 1, 59.1, true],
  ["OneDrive logs (>7d old)", 29, 1.2, false],
  ["Steam web cache", 13, 17.8, true],
];

function moleSummary(): PlanSummary {
  const cats: CategorySummary[] = MOLE_GROUPS.map(([d, n, mb, isDir]) => ({
    id: `mole:${d}`,
    requiresAdmin: false,
    totalBytes: Math.round(mb * MB),
    itemCount: n,
    skippedRecent: 0,
    skippedInaccessible: 0,
    forceTrash: false,
    permanent: false,
    samples: Array.from({ length: Math.min(n, 8) }, (_, i) => ({
      path: `C:\\Users\\demo\\AppData\\Local\\${d.split(" ")[0]}\\${isDir ? "Cache_Data" + i : Math.random().toString(36).slice(2, 10) + ".tmp"}`,
      size: (mb * MB) / n,
      isDir,
    })),
  }));
  return {
    planId: Math.random().toString(36).slice(2),
    schemaVersion: 1,
    engine: "mole",
    kind: "clean",
    createdAt: Date.now() / 1000,
    totalBytes: cats.reduce((a, c) => a + c.totalBytes, 0),
    totalItems: cats.reduce((a, c) => a + c.itemCount, 0),
    categories: cats,
  };
}

const apps: AppEntry[] = [
  ["Visual Studio Code", "Microsoft Corporation", "1.96.2", 412],
  ["Google Chrome", "Google LLC", "131.0.6778", 640],
  ["7-Zip 24.08 (x64)", "Igor Pavlov", "24.08", 6],
  ["Discord", "Discord Inc.", "1.0.9175", 389],
  ["Spotify", "Spotify AB", "1.2.52", 280],
  ["VLC media player", "VideoLAN", "3.0.21", 172],
  ["Steam", "Valve Corporation", "2.10.91", 1024],
  ["Node.js", "Node.js Foundation", "24.13.1", 98],
  ["Git", "The Git Development Community", "2.53.0", 341],
  ["Notion", "Notion Labs, Inc", "4.2.0", 315],
  ["OBS Studio", "OBS Project", "31.0.0", 520],
  ["Figma", "Figma, Inc.", "124.6.5", 260],
].map(([name, publisher, version, mb], i) => ({
  id: `HKLM64|app${i}`,
  name: name as string,
  publisher: publisher as string,
  version: version as string,
  sizeBytes: (mb as number) * MB,
  installDate: "20261102",
  installLocation: `C:\\Program Files\\${name}`,
  canUninstall: true,
  isMsi: i % 3 === 0,
  scope: i % 4 === 0 ? "user" : "machine",
  arch: "x64",
}));

const drives: DiskInfo[] = [
  { name: "Windows", mount: "C:\\", total: 476 * GB, available: 118 * GB, fileSystem: "NTFS", removable: false, isSystem: true },
  { name: "Data", mount: "D:\\", total: 931 * GB, available: 402 * GB, fileSystem: "NTFS", removable: false, isSystem: false },
  { name: "SANDISK", mount: "E:\\", total: 58 * GB, available: 21 * GB, fileSystem: "exFAT", removable: true, isSystem: false },
];

function fakeNode(path: string, analysisId: string, root: string): NodeView {
  const names = ["Users", "Windows", "Program Files", "Program Files (x86)", "ProgramData", "Games", "Projects", "Videos", "Downloads", "AppData"];
  const entries = names.map((n, i) => ({
    name: n,
    path: `${path.replace(/\\$/, "")}\\${n}`,
    size: Math.round((80 / (i + 1.3)) * GB * rnd(0.6, 1.1)),
    isDir: true,
    fileCount: Math.round(rnd(500, 90000)),
  }));
  entries.push({ name: "pagefile.sys", path: `${path}\\pagefile.sys`, size: 12 * GB, isDir: false, fileCount: 1 });
  entries.sort((a, b) => b.size - a.size);
  const parts = path.replace(/\\$/, "").split("\\");
  return {
    analysisId,
    root,
    path,
    name: parts[parts.length - 1] || path,
    parent: path === root ? null : parts.slice(0, -1).join("\\") || root,
    size: entries.reduce((a, e) => a + e.size, 0),
    fileCount: entries.reduce((a, e) => a + e.fileCount, 0),
    inaccessible: 14,
    entries,
    otherFilesBytes: 320 * MB,
    otherFilesCount: 42,
  };
}

let rx = 0;
function snapshot(withProcs: boolean): SystemSnapshot {
  rx = Math.max(0, rx + rnd(-200, 260) * 1024);
  return {
    cpuUsage: rnd(6, 38),
    cpuCores: Array.from({ length: 12 }, () => rnd(1, 60)),
    cpuBrand: "AMD Ryzen 7 7800X3D 8-Core Processor",
    cpuFrequency: 4200,
    memoryTotal: 32 * GB,
    memoryUsed: rnd(13, 16) * GB,
    swapTotal: 8 * GB,
    swapUsed: 1.2 * GB,
    netRxPerSec: Math.round(rx + rnd(10, 90) * 1024),
    netTxPerSec: Math.round(rnd(4, 40) * 1024),
    uptime: 3 * 86400 + 4 * 3600,
    osName: "Windows 11 Home 25H2",
    osVersion: "10.0.26300",
    hostName: "DEMO-PC",
    processes: withProcs
      ? [
          ["chrome.exe", 2.1 * GB, 4.2],
          ["Code.exe", 1.4 * GB, 2.1],
          ["Discord.exe", 620 * MB, 0.8],
          ["explorer.exe", 310 * MB, 0.4],
          ["Spotify.exe", 280 * MB, 0.6],
          ["MsMpEng.exe", 240 * MB, 1.2],
          ["bizave-cleaner.exe", 92 * MB, 0.3],
          ["dwm.exe", 88 * MB, 1.0],
        ].map(([name, memory, cpu], i) => ({ pid: 1000 + i * 37, name: name as string, memory: memory as number, cpu: (cpu as number) * rnd(0.7, 1.3) }))
      : [],
  };
}

const engines = (): EngineInfo[] => [
  {
    id: "native",
    name: "Bizave Native",
    version: "0.1.0",
    available: true,
    status: "ready",
    location: null,
    license: "GPL-3.0-or-later",
    provenance: null,
    capabilities: ["scan", "execute_plan", "trash", "project_artifacts"].map((id) => ({ id, enabled: true, reason: null })),
  },
  {
    id: "mole",
    name: "Mole CLI",
    version: moleVersion,
    available: true,
    status: moleVersion === "1.47.0" ? "bundled" : "updated",
    location: "C:\\Users\\demo\\AppData\\Local\\Bizave Cleaner\\mole",
    license: "GPL-3.0",
    provenance: { tag: `V${moleVersion}-windows`, version: moleVersion, signer: "CN=Faberon Technology Limited" },
    capabilities: [
      { id: "clean", enabled: true, reason: null },
      { id: "preview_clean", enabled: true, reason: null },
      { id: "purge", enabled: false, reason: "not_integrated" },
      { id: "optimize", enabled: false, reason: "not_integrated" },
    ],
  },
];

function record(kind: string, title: string, r: ActionResult, cats: string[]) {
  history = [
    {
      id: history.length + 1,
      kind,
      title,
      status: r.status,
      engine: "native",
      startedAt: Date.now() / 1000 - r.durationMs / 1000,
      finishedAt: Date.now() / 1000,
      estimatedBytes: r.estimatedBytes,
      freedBytes: r.freedBytes,
      deleted: r.deleted,
      skipped: r.skipped,
      failed: r.failed,
      trashed: r.trashed,
      details: { categories: cats, errors: r.errors },
    },
    ...history,
  ];
}

export function mockListen(cb: (p: JobProgress) => void): () => void {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

export async function mockInvoke<T>(cmd: string, a: Record<string, any> = {}): Promise<T> {
  const r = await handle(cmd, a);
  return r as T;
}

async function handle(cmd: string, a: Record<string, any>): Promise<unknown> {
  switch (cmd) {
    case "app_info":
      return { version: "0.2.0", platform: "windows", elevated: false, schemaVersion: 1, dataDir: "%APPDATA%\\app.bizave.cleaner", portable: false };
    case "get_settings":
      return settings;
    case "save_settings":
      settings = a.settings;
      localStorage.setItem("bizave.settings", JSON.stringify(settings));
      return settings;
    case "cancel_job":
      cancelled.add(a.jobId);
      return true;
    case "list_categories":
      return categories;
    case "scan": {
      const req = a.request as ScanRequest;
      if (req.engine === "mole") {
        await job(a.jobId, "scan", 40, 3200, rnd(1.5, 4) * GB);
        const s = moleSummary();
        plans.set(s.planId, s);
        return s;
      }
      const dev = req.categories.every((c) => c.startsWith("dev_"));
      await job(a.jobId, "scan", 30, 2200, rnd(0.5, 3) * GB);
      const s = makeSummary(req.categories, dev ? "dev" : "clean", req.projectRoot);
      plans.set(s.planId, s);
      return s;
    }
    case "discard_plan":
      plans.delete(a.planId);
      return null;
    case "execute": {
      const req = a.request as ExecuteRequest;
      const plan = plans.get(req.planId);
      if (!plan) throw { code: "plan_not_found", message: "Plan introuvable" };
      plans.delete(req.planId);
      const cats = plan.categories.filter((c) => req.categories.includes(c.id));
      const est = cats.reduce((x, c) => x + c.totalBytes, 0);
      const t0 = Date.now();
      let status: ActionResult["status"] = "completed";
      try {
        await job(a.jobId, "execute", 40, 2600, est * 0.94);
      } catch {
        status = "cancelled";
      }
      const items = cats.reduce((x, c) => x + c.itemCount, 0);
      const failed = status === "cancelled" ? 0 : Math.round(items * 0.01);
      const res: ActionResult = {
        planId: req.planId,
        status: failed > 0 ? "partial" : status,
        estimatedBytes: est,
        freedBytes: status === "cancelled" ? est * 0.4 : est * 0.94,
        deleted: status === "cancelled" ? Math.round(items * 0.4) : items - failed - req.excludedPaths.length,
        skipped: req.excludedPaths.length + Math.round(items * 0.005),
        failed,
        trashed: req.useTrash || plan.kind === "leftovers",
        durationMs: Date.now() - t0,
        errors: Array.from({ length: Math.min(failed, 6) }, (_, i) => ({
          path: `C:\\Users\\demo\\AppData\\Local\\Temp\\locked-${i}.tmp`,
          reason: "Le processus ne peut pas accéder au fichier car il est utilisé par un autre processus. (os error 32)",
        })),
      };
      record(plan.kind, plan.kind === "leftovers" ? "App" : "", res, req.categories);
      return res;
    }
    case "list_profiles":
      return profiles;
    case "save_profile":
      profiles = [...profiles, { id: profiles.length + 1, name: a.name, group: a.group, categories: a.categories, createdAt: Date.now() / 1000 }];
      return profiles.length;
    case "delete_profile":
      profiles = profiles.filter((p) => p.id !== a.id);
      return null;
    case "list_history":
      await sleep(250);
      return history;
    case "clear_history":
      history = [];
      return null;
    case "list_apps":
      await sleep(700);
      return apps;
    case "uninstall_app":
      await sleep(2500);
      return { exitCode: 0, stillInstalled: false };
    case "scan_leftovers": {
      await job(a.jobId, "scan", 10, 1200, 180 * MB);
      const s = makeSummary(["app_leftovers"], "leftovers", `C:\\Users\\demo\\AppData\\Roaming\\${a.name}`);
      plans.set(s.planId, s);
      return s;
    }
    case "list_drives":
      await sleep(300);
      return drives;
    case "analyze_path": {
      await job(a.jobId, "analyze", 30, 2400, 290 * GB);
      return fakeNode(a.path, "a1", a.path);
    }
    case "analysis_view":
      await sleep(120);
      return fakeNode(a.path ?? "C:\\", a.analysisId, "C:\\");
    case "reveal_path":
      return null;
    case "system_snapshot":
      return snapshot(!!a.processes);
    case "run_maintenance":
      await sleep(900);
      return "ok";
    case "engines_info":
      await sleep(400);
      return engines();
    case "mole_preview":
      await sleep(1500);
      return {
        command: "mo clean --dry-run",
        output: [
          "Clean Your Windows",
          "",
          "Dry Run Mode - Preview only, no deletions",
          "",
          "➤ User essentials",
          "  ○ User temp files (>7d old) (145 items, 58,2MB dry)",
          "  ○ Error reports (9 items, 163MB dry)",
          "",
          "➤ Browser caches",
          "  ○ Edge Cache (2 items, 7,2MB dry)",
          "",
          "Potential space: 3,02GB | Items: 259",
        ].join("\n"),
        exitCode: 0,
        durationMs: 1500,
      };
    case "check_updates":
      await sleep(900);
      return {
        app: { current: "0.2.0", latest: { tag: "v0.2.0", version: "0.2.0", name: "Bizave Cleaner 0.2.0", notes: "", page: "https://github.com/kabomane/bizave-cleaner/releases", publishedAt: new Date().toISOString() }, updateAvailable: false, error: null },
        mole: { current: moleVersion, latest: { tag: "V1.48.0-windows", version: "1.48.0", name: "V1.48.0-windows Clear", notes: "", page: "https://github.com/tw93/Mole/releases/tag/V1.48.0-windows", publishedAt: new Date().toISOString() }, updateAvailable: moleVersion !== "1.48.0", error: null },
        portable: false,
        checkedAt: Date.now() / 1000,
      };
    case "update_mole":
      await job(a.jobId, "download", 30, 2600, 4.4 * MB);
      moleVersion = "1.48.0";
      return moleVersion;
    case "update_app":
      await job(a.jobId, "download", 30, 2600, 4.1 * MB);
      return null;
    default:
      throw { code: "unsupported", message: `Commande inconnue : ${cmd}` };
  }
}
