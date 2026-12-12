// Miroir du contrat de données du Core Rust (core/types.rs, schéma v1).
export type Risk = "low" | "medium";
export type Group = "clean" | "dev" | "apps";

export interface CategoryInfo {
  id: string;
  group: Group;
  risk: Risk;
  requiresAdmin: boolean;
  available: boolean;
  unavailableReason: string | null;
  roots: string[];
  needsProjectRoot: boolean;
  minAgeHours: number;
  engine: string;
  /** Analysée sur le disque choisi. */
  driveScoped: boolean;
  /** Proposée seulement pour un disque autre que le disque système. */
  otherDrivesOnly: boolean;
}

export interface ScanRequest {
  categories: string[];
  projectRoot?: string | null;
  /** `mole` : analyse complète par Mole ; sinon moteur natif. */
  engine?: "mole" | null;
  /** Disque visé (ex. `E:\\`) ; absent : disque système. */
  drive?: string | null;
}

export interface ItemSample {
  path: string;
  size: number;
  isDir: boolean;
}

export interface CategorySummary {
  id: string;
  requiresAdmin: boolean;
  totalBytes: number;
  itemCount: number;
  skippedRecent: number;
  skippedInaccessible: number;
  forceTrash: boolean;
  /** Suppression définitive imposée (Corbeille elle-même, disque externe). */
  permanent: boolean;
  samples: ItemSample[];
}

export interface PlanSummary {
  planId: string;
  schemaVersion: number;
  engine: string;
  kind: string;
  createdAt: number;
  totalBytes: number;
  totalItems: number;
  categories: CategorySummary[];
}

export interface ExecuteRequest {
  planId: string;
  categories: string[];
  excludedPaths: string[];
  useTrash: boolean;
}

export type ResultStatus = "completed" | "partial" | "cancelled" | "failed";

export interface ActionResult {
  planId: string;
  status: ResultStatus;
  estimatedBytes: number;
  freedBytes: number;
  deleted: number;
  skipped: number;
  failed: number;
  trashed: boolean;
  durationMs: number;
  errors: { path: string; reason: string }[];
}

export interface JobProgress {
  jobId: string;
  phase: string;
  current: number;
  total: number;
  bytes: number;
  message: string | null;
}

export interface Settings {
  language: "fr" | "en";
  theme: "system" | "light" | "dark";
  exclusions: string[];
  useTrash: boolean;
  reduceMotion: boolean;
  allowLocalMole: boolean;
  checkUpdates: boolean;
}

export interface Operation {
  id: number;
  kind: string;
  title: string;
  status: string;
  engine: string;
  startedAt: number;
  finishedAt: number;
  estimatedBytes: number;
  freedBytes: number;
  deleted: number;
  skipped: number;
  failed: number;
  trashed: boolean;
  details: { categories?: string[]; errors?: { path: string; reason: string }[] } | null;
}

export interface Profile {
  id: number;
  name: string;
  group: string;
  categories: string[];
  createdAt: number;
}

export interface AppEntry {
  id: string;
  name: string;
  publisher: string | null;
  version: string | null;
  sizeBytes: number | null;
  installDate: string | null;
  installLocation: string | null;
  canUninstall: boolean;
  isMsi: boolean;
  scope: string;
  arch: string;
}

export interface UninstallOutcome {
  exitCode: number | null;
  stillInstalled: boolean;
}

export interface DiskInfo {
  name: string;
  mount: string;
  total: number;
  available: number;
  fileSystem: string;
  removable: boolean;
  isSystem: boolean;
}

export interface EntryView {
  name: string;
  path: string;
  size: number;
  isDir: boolean;
  fileCount: number;
}

export interface NodeView {
  analysisId: string;
  root: string;
  path: string;
  name: string;
  parent: string | null;
  size: number;
  fileCount: number;
  inaccessible: number;
  entries: EntryView[];
  otherFilesBytes: number;
  otherFilesCount: number;
}

export interface ProcessInfo {
  pid: number;
  name: string;
  memory: number;
  cpu: number;
}

export interface SystemSnapshot {
  cpuUsage: number;
  cpuCores: number[];
  cpuBrand: string;
  cpuFrequency: number;
  memoryTotal: number;
  memoryUsed: number;
  swapTotal: number;
  swapUsed: number;
  netRxPerSec: number;
  netTxPerSec: number;
  uptime: number;
  osName: string;
  osVersion: string;
  hostName: string;
  processes: ProcessInfo[];
}

export interface Capability {
  id: string;
  enabled: boolean;
  reason: string | null;
}

export interface EngineInfo {
  id: string;
  name: string;
  version: string | null;
  available: boolean;
  status: string;
  location: string | null;
  license: string;
  provenance: Record<string, unknown> | null;
  capabilities: Capability[];
}

export interface MolePreview {
  command: string;
  output: string;
  exitCode: number | null;
  durationMs: number;
}

export interface AppInfo {
  version: string;
  platform: string;
  elevated: boolean;
  schemaVersion: number;
  dataDir: string;
  portable: boolean;
}

export interface Release {
  tag: string;
  version: string;
  name: string;
  notes: string;
  page: string;
  publishedAt: string;
}

export interface ComponentStatus {
  current: string | null;
  latest: Release | null;
  updateAvailable: boolean;
  error: string | null;
}

export interface UpdateStatus {
  app: ComponentStatus;
  mole: ComponentStatus;
  portable: boolean;
  checkedAt: number;
}

export interface AppError {
  code: string;
  message: string;
}
