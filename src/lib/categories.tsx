import {
  Box,
  Boxes,
  Bug,
  Clock,
  Code2,
  Download,
  Folder,
  FolderGit2,
  Gamepad2,
  Globe,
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
};

export function CategoryIcon({ id, className }: { id: string; className?: string }) {
  const I = ICONS[id] ?? Folder;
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
};

export function hueStyle(id: string): React.CSSProperties {
  const h = HUES[id] ?? 210;
  return {
    color: `hsl(${h} 70% 48%)`,
    background: `hsl(${h} 80% 55% / 0.12)`,
  };
}
