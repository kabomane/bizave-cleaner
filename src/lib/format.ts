import type { Lang } from "./i18n";

const UNITS: Record<Lang, string[]> = {
  fr: ["o", "Ko", "Mo", "Go", "To"],
  en: ["B", "KB", "MB", "GB", "TB"],
};

export function formatBytes(bytes: number, lang: Lang = "fr", digits = 1): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return `0 ${UNITS[lang][0]}`;
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), 4);
  const v = bytes / Math.pow(1024, i);
  const d = i === 0 ? 0 : v >= 100 ? 0 : digits;
  return `${v.toLocaleString(lang === "fr" ? "fr-FR" : "en-US", { maximumFractionDigits: d, minimumFractionDigits: d })} ${UNITS[lang][i]}`;
}

export function splitBytes(bytes: number, lang: Lang = "fr"): [string, string] {
  const s = formatBytes(bytes, lang);
  const idx = s.lastIndexOf(" ");
  return [s.slice(0, idx), s.slice(idx + 1)];
}

export function formatNumber(n: number, lang: Lang = "fr"): string {
  return Math.round(n).toLocaleString(lang === "fr" ? "fr-FR" : "en-US");
}

export function formatDate(ts: number, lang: Lang = "fr"): string {
  return new Date(ts * 1000).toLocaleString(lang === "fr" ? "fr-FR" : "en-US", {
    day: "numeric",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function formatRelative(ts: number, lang: Lang = "fr"): string {
  const diff = ts * 1000 - Date.now();
  const rtf = new Intl.RelativeTimeFormat(lang, { numeric: "auto" });
  const abs = Math.abs(diff);
  if (abs < 60_000) return rtf.format(Math.round(diff / 1000), "second");
  if (abs < 3_600_000) return rtf.format(Math.round(diff / 60_000), "minute");
  if (abs < 86_400_000) return rtf.format(Math.round(diff / 3_600_000), "hour");
  return rtf.format(Math.round(diff / 86_400_000), "day");
}

export function formatDuration(ms: number, lang: Lang = "fr"): string {
  if (ms < 1000) return `${Math.max(ms, 1)} ms`;
  const s = Math.round(ms / 1000);
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  return lang === "fr" ? `${m} min ${s % 60} s` : `${m}m ${s % 60}s`;
}

export function formatUptime(secs: number, lang: Lang = "fr"): string {
  const d = Math.floor(secs / 86400);
  const h = Math.floor((secs % 86400) / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const j = lang === "fr" ? "j" : "d";
  return d > 0 ? `${d} ${j} ${h} h` : `${h} h ${m} min`;
}

export function uid(): string {
  return typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : Math.random().toString(36).slice(2) + Date.now().toString(36);
}
