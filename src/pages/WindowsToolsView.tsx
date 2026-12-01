import { ExternalLink, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ToolCard } from "../components/tools/ToolCard";
import { Button } from "../components/ui/Button";
import { AlertBanner } from "../components/ui/Feedback";
import { formatBytes } from "../lib/format";
import { type NativeTool, type NativeToolsReport, nativeToolsApi } from "../lib/ipcNativeTools";
import { tx } from "../lib/messages";

interface WindowsToolsViewProps {
  onToast: (message: string) => void;
}

const NEEDS = "nativeTools.needsAdmin";

export function WindowsToolsView({ onToast }: WindowsToolsViewProps) {
  const { t } = useTranslation();
  const [report, setReport] = useState<NativeToolsReport | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    setError(null);
    nativeToolsApi
      .report()
      .then(setReport)
      .catch((e) => setError(tx(e)));
  }, []);
  useEffect(() => {
    load();
  }, [load]);

  const open = (tool: NativeTool) => {
    nativeToolsApi.open(tool).catch((e) => onToast(tx(e)));
  };
  const openButton = (tool: NativeTool, label: string) => (
    <Button key={tool} onClick={() => open(tool)}>
      <ExternalLink size={14} aria-hidden="true" />
      {label}
    </Button>
  );

  const shadow = report?.shadow;
  const old = report?.windowsOld;
  const compact = report?.compactOs;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between gap-3 flex-wrap">
        <div>
          <h2 className="m-0 text-[18px] font-semibold text-fg-primary">
            {t("nativeTools.title")}
          </h2>
          <p className="m-0 mt-1 text-[12.5px] text-fg-secondary">{t("nativeTools.subtitle")}</p>
        </div>
        <Button onClick={load}>
          <RefreshCw size={14} aria-hidden="true" />
          {t("nativeTools.refresh")}
        </Button>
      </div>
      {error && <AlertBanner tone="danger">{error}</AlertBanner>}
      <div className="grid gap-4 grid-cols-1 xl:grid-cols-2">
        <ToolCard
          id="tool-shadow"
          title={t("nativeTools.shadow.title")}
          status={
            !shadow
              ? t("nativeTools.reading")
              : shadow.status === "ok"
                ? t("nativeTools.shadow.count", { count: shadow.entries.length })
                : shadow.status === "needs_admin"
                  ? t(NEEDS)
                  : t("nativeTools.unavailable")
          }
          statusTone={shadow?.status === "ok" ? "success" : "warning"}
          explanation={t("nativeTools.shadow.explanation")}
          risk={t("nativeTools.shadow.risk")}
          actions={[
            openButton("system_protection", t("nativeTools.shadow.openProtection")),
            openButton("disk_cleanup", t("nativeTools.openCleanmgr")),
          ]}
        >
          {shadow?.status === "ok" && shadow.entries.length === 0 && (
            <p className="m-0 text-[12.5px] text-fg-secondary">{t("nativeTools.shadow.none")}</p>
          )}
          {shadow?.status === "ok" && shadow.entries.length > 0 && (
            <ul className="m-0 p-0 list-none flex flex-col gap-1 text-[12.5px] text-fg-primary">
              {shadow.entries.map((e) => (
                <li key={`${e.drive ?? "volume"}-${e.allocatedBytes}-${e.usedBytes}`}>
                  {t("nativeTools.shadow.entry", {
                    drive: e.drive ?? t("nativeTools.shadow.noDrive"),
                    used: formatBytes(e.usedBytes),
                    max:
                      e.maxBytes === null
                        ? t("nativeTools.shadow.unlimited")
                        : formatBytes(e.maxBytes),
                  })}
                </li>
              ))}
            </ul>
          )}
          <p className="m-0 text-[12px] text-fg-secondary">{t("nativeTools.shadow.howTo")}</p>
        </ToolCard>

        <ToolCard
          id="tool-windows-old"
          title={t("nativeTools.windowsOld.title")}
          status={
            !old
              ? t("nativeTools.reading")
              : old.exists
                ? old.allocatedBytes === null
                  ? t("nativeTools.windowsOld.sizeUnknown")
                  : formatBytes(old.allocatedBytes)
                : t("nativeTools.windowsOld.absent")
          }
          statusTone={old?.exists ? "warning" : "neutral"}
          explanation={t("nativeTools.windowsOld.explanation")}
          risk={t("nativeTools.windowsOld.risk")}
          actions={openButton("storage_settings", t("nativeTools.windowsOld.openSettings"))}
        />

        <ToolCard
          id="tool-compactos"
          title={t("nativeTools.compactOs.title")}
          status={
            !compact
              ? t("nativeTools.reading")
              : compact.status === "ok"
                ? t("nativeTools.compactOs.read")
                : t("nativeTools.unavailable")
          }
          explanation={t("nativeTools.compactOs.explanation")}
          risk={t("nativeTools.compactOs.risk")}
          actions={null}
        >
          {compact?.status === "ok" && compact.text && (
            <p className="m-0 text-[12.5px] text-fg-primary" lang="und">
              <span className="text-fg-secondary">{t("nativeTools.compactOs.toolSays")} </span>
              {compact.text}
            </p>
          )}
          <p className="m-0 text-[12px] text-fg-secondary">
            {t("nativeTools.compactOs.folderHint")}
          </p>
        </ToolCard>

        <ToolCard
          id="tool-cleanmgr"
          title={t("nativeTools.cleanmgr.title")}
          status={t("nativeTools.cleanmgr.status")}
          explanation={t("nativeTools.cleanmgr.explanation")}
          risk={t("nativeTools.cleanmgr.risk")}
          actions={openButton("disk_cleanup", t("nativeTools.openCleanmgr"))}
        />
      </div>
    </div>
  );
}
