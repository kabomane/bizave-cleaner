import { AnimatePresence, motion } from "motion/react";
import { Check, Cpu, Eye, FolderPlus, Languages, Lock, Monitor, Moon, ShieldCheck, Sun, Trash2, X } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { Badge, Button, Card, IconButton, Item, Modal, PageHeader, ProgressBar, Segmented, SectionTitle, Skeleton, Stagger, Toggle, cx } from "../components/ui";
import { api, pickFolder } from "../lib/api";
import { useApp, useJob } from "../lib/store";
import type { EngineInfo, MolePreview, Profile } from "../lib/types";

function Row({ title, desc, children }: { title: string; desc?: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-6 border-b border-line px-5 py-4 last:border-0">
      <div className="min-w-0">
        <div className="text-sm font-medium">{title}</div>
        {desc && <div className="mt-0.5 text-xs text-fg-3">{desc}</div>}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

export function SettingsPage() {
  const { t, settings, updateSettings, info, toast, errorText } = useApp();
  const [engines, setEngines] = useState<EngineInfo[] | null>(null);
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [preview, setPreview] = useState<MolePreview | null>(null);
  const [previewOpen, setPreviewOpen] = useState(false);
  const job = useJob();

  const loadEngines = () => {
    setEngines(null);
    api.enginesInfo().then(setEngines).catch(() => setEngines([]));
  };
  useEffect(loadEngines, [settings.allowLocalMole]);
  useEffect(() => {
    api.listProfiles().then(setProfiles).catch(() => {});
  }, []);

  const save = async (patch: Parameters<typeof updateSettings>[0]) => {
    await updateSettings(patch);
    toast("success", t("settings.saved"));
  };

  const addExclusion = async () => {
    const f = await pickFolder();
    if (f && !settings.exclusions.includes(f)) save({ exclusions: [...settings.exclusions, f] });
  };

  const runPreview = async () => {
    setPreview(null);
    setPreviewOpen(true);
    try {
      setPreview(await job.run((id) => api.molePreview(id)));
    } catch (e) {
      setPreviewOpen(false);
      toast("error", errorText(e));
    }
  };

  return (
    <>
      <PageHeader title={t("settings.title")} subtitle={t("settings.subtitle")} />
      <Stagger className="flex flex-col gap-7">
        <Item>
          <SectionTitle>{t("settings.appearance")}</SectionTitle>
          <Card>
            <Row title={t("settings.theme")}>
              <Segmented
                value={settings.theme}
                onChange={(v) => save({ theme: v })}
                options={[
                  { value: "system", label: <><Monitor className="size-3.5" />{t("settings.theme.system")}</> },
                  { value: "light", label: <><Sun className="size-3.5" />{t("settings.theme.light")}</> },
                  { value: "dark", label: <><Moon className="size-3.5" />{t("settings.theme.dark")}</> },
                ]}
              />
            </Row>
            <Row title={t("settings.language")}>
              <Segmented
                value={settings.language}
                onChange={(v) => save({ language: v })}
                options={[
                  { value: "fr", label: <><Languages className="size-3.5" />Français</> },
                  { value: "en", label: "English" },
                ]}
              />
            </Row>
            <Row title={t("settings.motion")} desc={t("settings.motion.desc")}>
              <Toggle checked={settings.reduceMotion} onChange={(v) => save({ reduceMotion: v })} label={t("settings.motion")} />
            </Row>
          </Card>
        </Item>

        <Item>
          <SectionTitle>{t("settings.cleaning")}</SectionTitle>
          <Card>
            <Row title={t("settings.trash")} desc={t("settings.trash.desc")}>
              <Toggle checked={settings.useTrash} onChange={(v) => save({ useTrash: v })} label={t("settings.trash")} />
            </Row>
            <div className="px-5 py-4">
              <div className="flex items-center justify-between">
                <div>
                  <div className="text-sm font-medium">{t("settings.exclusions")}</div>
                  <div className="mt-0.5 text-xs text-fg-3">{t("settings.exclusions.desc")}</div>
                </div>
                <Button size="sm" variant="subtle" icon={<FolderPlus className="size-3.5" />} onClick={addExclusion}>
                  {t("common.add")}
                </Button>
              </div>
              <div className="mt-3 flex flex-col gap-1.5">
                <AnimatePresence initial={false}>
                  {settings.exclusions.length === 0 && (
                    <motion.div key="empty" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} className="text-xs text-fg-3">
                      {t("settings.exclusions.empty")}
                    </motion.div>
                  )}
                  {settings.exclusions.map((e) => (
                    <motion.div
                      key={e}
                      layout
                      initial={{ opacity: 0, x: -10 }}
                      animate={{ opacity: 1, x: 0 }}
                      exit={{ opacity: 0, x: 20, height: 0 }}
                      className="flex items-center gap-2 rounded-lg bg-surface-2 px-3 py-1.5"
                    >
                      <Lock className="size-3.5 text-fg-3" />
                      <span className="selectable min-w-0 flex-1 truncate font-mono text-xs">{e}</span>
                      <IconButton label={t("common.delete")} onClick={() => save({ exclusions: settings.exclusions.filter((x) => x !== e) })}>
                        <X className="size-3.5" />
                      </IconButton>
                    </motion.div>
                  ))}
                </AnimatePresence>
              </div>
            </div>
          </Card>
        </Item>

        <Item>
          <SectionTitle>{t("settings.profiles")}</SectionTitle>
          <Card>
            {profiles.length === 0 ? (
              <div className="px-5 py-4 text-sm text-fg-3">{t("settings.profiles.empty")}</div>
            ) : (
              <AnimatePresence initial={false}>
                {profiles.map((p) => (
                  <motion.div key={p.id} layout exit={{ opacity: 0, height: 0 }} className="flex items-center gap-3 border-b border-line px-5 py-3 last:border-0">
                    <span className="text-sm font-medium">{p.name}</span>
                    <Badge>{t(`nav.${p.group}`)}</Badge>
                    <span className="min-w-0 flex-1 truncate text-xs text-fg-3">{p.categories.map((c) => t(`cat.${c}.name`)).join(", ")}</span>
                    <IconButton
                      label={t("common.delete")}
                      onClick={async () => {
                        await api.deleteProfile(p.id);
                        setProfiles((ps) => ps.filter((x) => x.id !== p.id));
                      }}
                    >
                      <Trash2 className="size-3.5" />
                    </IconButton>
                  </motion.div>
                ))}
              </AnimatePresence>
            )}
          </Card>
        </Item>

        <Item>
          <SectionTitle>{t("settings.engines")}</SectionTitle>
          {!engines ? (
            <Skeleton className="h-40" />
          ) : (
            <div className="flex flex-col gap-3">
              {engines.map((e) => (
                <Card key={e.id} className="p-5">
                  <div className="flex items-start gap-3.5">
                    <div className={cx("flex size-10 items-center justify-center rounded-xl", e.available ? "bg-success-soft text-success" : "bg-surface-3 text-fg-3")}>
                      <Cpu className="size-5" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="font-semibold">{e.name}</span>
                        {e.version && <span className="text-xs text-fg-3">{e.version}</span>}
                        <Badge tone={e.available ? "success" : e.status === "integrity_failed" ? "danger" : "neutral"}>{t(`settings.engine.status.${e.status}`)}</Badge>
                      </div>
                      {e.id === "native" && <p className="mt-1 text-xs text-fg-2">{t("settings.engine.native")}</p>}
                      <div className="mt-2 grid grid-cols-[auto_1fr] gap-x-4 gap-y-0.5 text-xs">
                        <span className="text-fg-3">{t("settings.engine.license")}</span>
                        <span>{e.license}</span>
                        {e.location && (
                          <>
                            <span className="text-fg-3">{t("settings.engine.location")}</span>
                            <span className="selectable truncate font-mono">{e.location}</span>
                          </>
                        )}
                        {typeof e.provenance?.commit === "string" && (
                          <>
                            <span className="text-fg-3">{t("settings.engine.commit")}</span>
                            <span className="selectable font-mono">{(e.provenance.commit as string).slice(0, 12)}</span>
                          </>
                        )}
                      </div>
                      <div className="mt-3 flex flex-wrap gap-1.5">
                        {e.capabilities.map((c) => (
                          <span key={c.id} title={c.reason ? t(`settings.engine.cap.reason.${c.reason}`) : undefined}>
                            <Badge tone={c.enabled ? "accent" : "neutral"} icon={c.enabled ? <Check className="size-3" /> : <X className="size-3" />}>
                              {c.id}
                            </Badge>
                          </span>
                        ))}
                      </div>
                      {e.id === "mole" && (
                        <>
                          <p className="mt-2 text-[11.5px] text-fg-3">{t("settings.engine.cap.reason.no_safe_adapter")}</p>
                          <div className="mt-4 flex flex-wrap items-center gap-3">
                            <Button size="sm" variant="subtle" icon={<Eye className="size-3.5" />} disabled={!e.available} onClick={runPreview}>
                              {t("settings.engine.preview")}
                            </Button>
                          </div>
                          <div className="mt-4 flex items-center justify-between gap-6 border-t border-line pt-4">
                            <div>
                              <div className="text-sm font-medium">{t("settings.engine.allowLocal")}</div>
                              <div className="mt-0.5 text-xs text-fg-3">{t("settings.engine.allowLocal.desc")}</div>
                            </div>
                            <Toggle checked={settings.allowLocalMole} onChange={(v) => save({ allowLocalMole: v })} label={t("settings.engine.allowLocal")} />
                          </div>
                        </>
                      )}
                    </div>
                  </div>
                </Card>
              ))}
            </div>
          )}
        </Item>

        <Item>
          <SectionTitle>{t("settings.about")}</SectionTitle>
          <Card className="p-5">
            <div className="flex items-center gap-4">
              <img src="/logo.svg" alt="" className="size-12 rounded-2xl" />
              <div>
                <div className="font-semibold">Bizave Cleaner</div>
                <div className="text-xs text-fg-3">
                  {t("settings.about.version")} {info?.version ?? "0.1.0"} · schéma {info?.schemaVersion ?? 1}
                </div>
              </div>
            </div>
            <div className="mt-4 flex flex-col gap-2 text-[13px] text-fg-2">
              <div className="flex items-start gap-2">
                <ShieldCheck className="mt-0.5 size-4 shrink-0 text-success" />
                {t("settings.about.privacy")}
              </div>
              <div className="pl-6 text-xs text-fg-3">{t("settings.about.license")}</div>
              {info?.dataDir && (
                <div className="pl-6 text-xs text-fg-3">
                  {t("settings.about.data")} : <span className="selectable font-mono">{info.dataDir}</span>
                </div>
              )}
            </div>
          </Card>
        </Item>
      </Stagger>

      <Modal open={previewOpen} onClose={() => !job.running && setPreviewOpen(false)} width={760} dismissable={!job.running}>
        <div className="p-7">
          <h2 className="text-lg font-semibold">{t("settings.engine.preview.title")}</h2>
          <p className="mt-1 text-xs text-fg-3">{t("settings.engine.preview.hint")}</p>
          {!preview ? (
            <div className="mt-6">
              <ProgressBar indeterminate />
              <div className="mt-4 flex justify-end">
                <Button size="sm" variant="ghost" onClick={job.cancel}>
                  {t("common.cancel")}
                </Button>
              </div>
            </div>
          ) : (
            <pre className="selectable scroll-area mt-4 max-h-[60vh] rounded-xl border border-line bg-surface-2 p-4 font-mono text-[11.5px] leading-relaxed whitespace-pre-wrap">
              {preview.output || "—"}
            </pre>
          )}
        </div>
      </Modal>
    </>
  );
}
