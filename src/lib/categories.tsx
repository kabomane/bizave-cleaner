import {
  Box,
  Boxes,
  Bug,
  Clock,
  Code2,
  Download,
  FileText,
  Folder,
  FolderGit2,
  Gamepad2,
  Globe,
  Apple,
  Image,
  Trash2,
  HardDriveDownload,
  Layers,
  Package,
  ShieldCheck,
  type LucideIcon,
} from "lucide-react";

const ICONS: Record<string, LucideIcon> = {
  user_temp: Clock,
  windows_temp: ShieldCheck,
  browser_cache: Globe,
  shader_cache: Gamepad2,
  crash_reports: Bug,
  windows_update_cache: Download,
  dev_npm: Package,
  dev_yarn: Package,
  dev_pip: Package,
  dev_go: Boxes,
  dev_nuget: Package,
  dev_cargo: Box,
  dev_gradle: Layers,
  dev_vscode: Code2,
  dev_projects: FolderGit2,
  app_leftovers: Folder,
  recycle_bin: Trash2,
  drive_mac_junk: Apple,
  drive_thumbs: Image,
  drive_chkdsk: HardDriveDownload,
};

export function CategoryIcon({ id, className }: { id: string; className?: string }) {
  const I = isMoleCategory(id) ? moleIcon(id.slice(MOLE_PREFIX.length)) : ICONS[id] ?? Folder;
  return <I className={className} strokeWidth={1.9} />;
}

/** Couleur d'accent stable par catégorie, pour les pastilles d'icônes. */
const HUES: Record<string, number> = {
  user_temp: 200,
  windows_temp: 215,
  browser_cache: 170,
  shader_cache: 280,
  crash_reports: 350,
  windows_update_cache: 230,
  dev_npm: 0,
  dev_yarn: 205,
  dev_pip: 50,
  dev_go: 190,
  dev_nuget: 260,
  dev_cargo: 25,
  dev_gradle: 150,
  dev_vscode: 210,
  dev_projects: 30,
  app_leftovers: 40,
  recycle_bin: 0,
  drive_mac_junk: 220,
  drive_thumbs: 300,
  drive_chkdsk: 35,
};

export function hueStyle(id: string): React.CSSProperties {
  const h = HUES[id] ?? (isMoleCategory(id) ? hashHue(id) : 210);
  return {
    color: `hsl(${h} 70% 48%)`,
    background: `hsl(${h} 80% 55% / 0.12)`,
  };
}

/* ------------------------------------------------------------ Groupes Mole */

const MOLE_PREFIX = "mole:";

/** Libellés français des groupes de Mole les plus courants (sinon libellé d'origine). */
const MOLE_FR: Record<string, string> = {
  "User temp files (>7d old)": "Fichiers temporaires (plus de 7 jours)",
  "User temp files": "Fichiers temporaires",
  "Error reports": "Rapports d'erreurs",
  "Old log files": "Anciens journaux",
  "Thumbnail cache": "Cache des miniatures",
  "Icon cache": "Cache des icônes",
  "Recycle Bin": "Corbeille",
  "Edge Cache": "Cache d'Edge",
  "Edge Code Cache": "Cache de code d'Edge",
  "Edge GPUCache": "Cache GPU d'Edge",
  "Edge ShaderCache": "Cache de shaders d'Edge",
  "Chrome Cache": "Cache de Chrome",
  "Chrome Code Cache": "Cache de code de Chrome",
  "Chrome GPUCache": "Cache GPU de Chrome",
  "Chrome ShaderCache": "Cache de shaders de Chrome",
  "Brave Cache": "Cache de Brave",
  "Firefox cache": "Cache de Firefox",
  "VS Code cache": "Cache de VS Code",
  "NuGet HTTP cache": "Cache HTTP NuGet",
  "Cargo registry cache": "Cache du registre Cargo",
  "npm cache": "Cache npm",
  "pip cache": "Cache pip",
  "Yarn cache": "Cache Yarn",
  "Go build cache": "Cache de compilation Go",
  "Gradle cache": "Cache Gradle",
  "OneDrive logs (>7d old)": "Journaux OneDrive (plus de 7 jours)",
  "Steam web cache": "Cache web de Steam",
  "Discord cache": "Cache de Discord",
  "Spotify cache": "Cache de Spotify",
  "Teams cache": "Cache de Teams",
  "Slack cache": "Cache de Slack",
};

export const isMoleCategory = (id: string) => id.startsWith(MOLE_PREFIX);

/** Nom affichable d'une catégorie, quel que soit le moteur qui l'a produite. */
export function categoryName(id: string, lang: string, t: (k: string) => string): string {
  if (isMoleCategory(id)) {
    const d = id.slice(MOLE_PREFIX.length);
    return lang === "fr" ? MOLE_FR[d] ?? d : d;
  }
  return t(`cat.${id}.name`);
}

function moleIcon(d: string): LucideIcon {
  const s = d.toLowerCase();
  if (s.includes("temp")) return Clock;
  if (s.includes("error") || s.includes("crash") || s.includes("dump")) return Bug;
  if (/(edge|chrome|firefox|brave|opera|vivaldi|browser)/.test(s)) return Globe;
  if (/(shader|steam|game|gpu|directx)/.test(s)) return Gamepad2;
  if (/(vs code|npm|pip|yarn|cargo|nuget|gradle|go build|maven|uv|rust|node)/.test(s)) return Code2;
  if (s.includes("log")) return FileText;
  if (s.includes("update") || s.includes("download")) return Download;
  return Layers;
}

function hashHue(s: string): number {
  let h = 0;
  for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) % 360;
  return h;
}
