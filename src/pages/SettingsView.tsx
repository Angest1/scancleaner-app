import {
  CheckCircle2,
  Database,
  RefreshCw,
  Server,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { BackgroundSection } from "../components/background/BackgroundSection";
import { ScheduledCleanSection } from "../components/scheduled/ScheduledCleanSection";
import { ExplorerMenuSection } from "../components/settings/ExplorerMenuSection";
import { HistorySection } from "../components/settings/HistorySection";
import { LanguageSection } from "../components/settings/LanguageSection";
import { Badge } from "../components/ui/Badge";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { AlertBanner } from "../components/ui/Feedback";
import { setLanguage } from "../lib/i18n";
import { type DriveInfo, api } from "../lib/ipc";
import type { AppSettings, IndexingServiceStatus } from "../lib/ipcTypes";
import { tx } from "../lib/messages";

interface SettingsViewProps {
  settings: AppSettings;
  serviceStatus: IndexingServiceStatus | null;
  drives: DriveInfo[];
  onSettingsChange: (next: AppSettings) => void;
  onServiceStatusChange: (next: IndexingServiceStatus) => void;
  onRescanAll: () => void;
}

export function SettingsView({
  settings,
  serviceStatus,
  drives,
  onSettingsChange,
  onServiceStatusChange,
  onRescanAll,
}: SettingsViewProps) {
  const { t } = useTranslation();
  const [saving, setSaving] = useState(false);
  const lastSave = useRef(0);
  const [svcBusy, setSvcBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .serviceStatus()
      .then(onServiceStatusChange)
      .catch(() => {});
  }, [onServiceStatusChange]);

  const updateSettings = (patch: Partial<AppSettings>) => {
    const next = { ...settings, ...patch };
    const id = ++lastSave.current;
    const latest = () => id === lastSave.current;
    // Shown at once: leaving a field and clicking another control are two changes in a row.
    onSettingsChange(next);
    setSaving(true);
    setError(null);
    setNotice(null);
    api
      .saveAppSettings(next)
      .then(async (saved) => {
        if (patch.language !== undefined) await setLanguage(await api.getLanguage());
        if (!latest()) return;
        onSettingsChange(saved);
        setNotice("settings.saved");
      })
      .catch((e) => {
        setError(String(e));
        if (latest()) onSettingsChange(settings);
      })
      .finally(() => latest() && setSaving(false));
  };

  const handleInstallService = () => {
    setSvcBusy(true);
    setError(null);
    setNotice(null);
    api
      .serviceInstall()
      .then((st) => {
        onServiceStatusChange(st);
        setNotice(st.running ? "settings.serviceActive" : "settings.uacSent");
      })
      .catch((e) => setError(String(e)))
      .finally(() => setSvcBusy(false));
  };

  const handleUninstallService = () => {
    setSvcBusy(true);
    setError(null);
    setNotice(null);
    api
      .serviceUninstall()
      .then((st) => {
        onServiceStatusChange(st);
        setNotice("settings.serviceRemoved");
      })
      .catch((e) => setError(String(e)))
      .finally(() => setSvcBusy(false));
  };

  return (
    <div className="sc-stagger flex flex-col gap-5 max-w-[920px] mx-auto">
      <div className="flex items-start justify-between flex-wrap gap-3">
        <div>
          <h1 className="m-0 text-[20px] font-semibold tracking-[-0.025em] text-fg-primary">
            {t("settings.title")}
          </h1>
          <p className="m-0 mt-1 text-[13px] text-fg-secondary text-pretty">
            {t("settings.subtitle")}
          </p>
        </div>

        <Button onClick={onRescanAll}>
          <RefreshCw size={13} />
          {t("settings.rescanAll")}
        </Button>
      </div>

      {notice && <AlertBanner tone="success">{t(notice)}</AlertBanner>}
      {error && <AlertBanner tone="danger">{tx(error)}</AlertBanner>}

      {/* Indexing Service (Section 4) */}
      <Card className="flex flex-col gap-4">
        <div className="flex items-start justify-between flex-wrap gap-3">
          <div className="flex items-start gap-3">
            <div className="w-10 h-10 rounded-[12px] bg-accent-soft border border-accent-border grid place-items-center text-accent shrink-0">
              <Server size={18} aria-hidden="true" />
            </div>
            <div>
              <div className="flex items-center gap-2 flex-wrap">
                <h2 className="m-0 text-[15px] font-semibold text-fg-primary">
                  {t("settings.service.title")}
                </h2>
                {serviceStatus?.outdated ? (
                  <Badge tone="warning">{t("settings.service.outdated")}</Badge>
                ) : serviceStatus?.running ? (
                  <Badge tone="success">
                    <CheckCircle2 size={11} />
                    {t("settings.service.active")}
                  </Badge>
                ) : serviceStatus?.installed ? (
                  <Badge tone="warning">{t("settings.service.stopped")}</Badge>
                ) : (
                  <Badge tone="neutral">{t("settings.service.notInstalled")}</Badge>
                )}
              </div>
              <p className="m-0 mt-1 text-[12.5px] text-fg-secondary text-pretty max-w-[62ch]">
                <Trans
                  i18nKey="settings.service.body"
                  components={{ code: <code className="mono" /> }}
                />
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            {serviceStatus?.installed ? (
              <>
                {serviceStatus.outdated && (
                  <Button variant="primary" onClick={handleInstallService} disabled={svcBusy}>
                    <ShieldCheck size={13} />
                    {svcBusy ? t("settings.service.installing") : t("settings.service.reinstall")}
                  </Button>
                )}
                <Button variant="danger" onClick={handleUninstallService} disabled={svcBusy}>
                  <Trash2 size={13} />
                  {svcBusy ? t("settings.service.uninstalling") : t("settings.service.uninstall")}
                </Button>
              </>
            ) : (
              <Button variant="primary" onClick={handleInstallService} disabled={svcBusy}>
                <ShieldCheck size={13} />
                {svcBusy ? t("settings.service.installing") : t("settings.service.install")}
              </Button>
            )}
          </div>
        </div>

        {serviceStatus?.outdated && (
          <AlertBanner tone="warning">{t("settings.service.outdatedBody")}</AlertBanner>
        )}

        <div className="rounded-[10px] bg-canvas border border-border-subtle px-3.5 py-2.5 text-[12px] text-fg-secondary flex flex-col gap-1">
          <div>
            <Trans
              i18nKey="settings.service.security"
              values={{ pipe: serviceStatus?.pipeName ?? "" }}
              components={{ b: <strong />, code: <code className="mono" /> }}
            />
          </div>
          {serviceStatus?.binaryPath && (
            <div className="mono text-[11px] text-fg-muted truncate">
              {t("settings.service.binary", { path: serviceStatus.binaryPath })}
            </div>
          )}
        </div>
      </Card>

      <LanguageSection
        value={settings.language}
        saving={saving}
        onChange={(language) => updateSettings({ language })}
      />

      <ExplorerMenuSection
        enabled={settings.explorerMenu === true}
        onChange={(explorerMenu) => updateSettings({ explorerMenu })}
      />

      <HistorySection
        value={settings.history}
        onChange={(history) => updateSettings({ history })}
      />

      <ScheduledCleanSection drives={drives} />

      <BackgroundSection
        settings={settings}
        saving={saving}
        drives={drives}
        onUpdate={updateSettings}
      />

      {/* Startup & Motion preferences */}
      <Card className="flex flex-col gap-4">
        <h2 className="m-0 text-[15px] font-semibold text-fg-primary">
          {t("settings.startup.title")}
        </h2>

        <label className="flex items-start justify-between gap-4 cursor-pointer py-1">
          <div className="flex items-start gap-2.5">
            <Sparkles size={16} className="text-fg-secondary mt-0.5 shrink-0" aria-hidden="true" />
            <div>
              <div className="text-[13.5px] font-medium text-fg-primary">
                {t("settings.startup.skipAnimation")}
              </div>
              <div className="text-[12px] text-fg-secondary">
                {t("settings.startup.skipAnimationHint")}
              </div>
            </div>
          </div>
          <input
            type="checkbox"
            className="mt-1 accent-accent w-4 h-4 shrink-0"
            checked={settings.skipStartupAnimation}
            disabled={saving}
            onChange={(e) => updateSettings({ skipStartupAnimation: e.target.checked })}
          />
        </label>

        <div className="border-t border-border-subtle" />

        <label className="flex items-start justify-between gap-4 cursor-pointer py-1">
          <div className="flex items-start gap-2.5">
            <Database size={16} className="text-fg-secondary mt-0.5 shrink-0" aria-hidden="true" />
            <div>
              <div className="text-[13.5px] font-medium text-fg-primary">
                {t("settings.startup.ads")}
              </div>
              <div className="text-[12px] text-fg-secondary">{t("settings.startup.adsHint")}</div>
            </div>
          </div>
          <input
            type="checkbox"
            className="mt-1 accent-accent w-4 h-4 shrink-0"
            checked={settings.includeAds}
            disabled={saving}
            onChange={(e) => updateSettings({ includeAds: e.target.checked })}
          />
        </label>

        <div className="border-t border-border-subtle" />

        <div className="flex items-center justify-between flex-wrap gap-3 py-1">
          <div>
            <div className="text-[13.5px] font-medium text-fg-primary">
              {t("settings.startup.uninstallTimeout")}
            </div>
            <div className="text-[12px] text-fg-secondary">
              {t("settings.startup.uninstallTimeoutHint")}
            </div>
          </div>
          <label className="inline-flex items-center gap-2 text-[12.5px] text-fg-secondary">
            <input
              type="number"
              name="uninstall-timeout-mins"
              min={1}
              max={60}
              className="w-[72px] h-8 px-2 rounded-[8px] bg-canvas border border-border-default mono text-[12.5px] text-fg-primary"
              value={settings.uninstallWatchTimeoutMins}
              onChange={(e) =>
                updateSettings({
                  uninstallWatchTimeoutMins: Math.max(
                    1,
                    Math.min(60, Number(e.target.value) || 10),
                  ),
                })
              }
            />
            {t("settings.startup.minutes")}
          </label>
        </div>
      </Card>

      <div className="text-[11.5px] text-fg-muted text-center">
        ScanCleaner ·{" "}
        <Trans
          i18nKey="settings.footer"
          values={{ path: "%APPDATA%\\ScanCleaner\\logs" }}
          components={{ code: <code className="mono" /> }}
        />
      </div>
    </div>
  );
}
