import { Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { formatBytes } from "../../lib/format";
import type { InstalledApp } from "../../lib/ipc";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { DetailDrawer, DetailField } from "../ui/DetailDrawer";
import { PathDisplay } from "../ui/PathDisplay";

interface AppDetailDrawerProps {
  app: InstalledApp;
  onClose: () => void;
  onUninstall: (app: InstalledApp) => void;
}

export function AppDetailDrawer({ app, onClose, onUninstall }: AppDetailDrawerProps) {
  const { t } = useTranslation();
  return (
    <DetailDrawer
      title={app.name}
      subtitle={app.publisher || t("apps.unknownPublisher")}
      badge={
        <Badge tone={app.source === "store_msix" ? "accent" : "neutral"}>
          {app.source === "store_msix" ? "Store / MSIX" : "Win32"}
        </Badge>
      }
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.close")}</Button>
          <Button
            variant="danger"
            onClick={() => {
              onUninstall(app);
              onClose();
            }}
          >
            <Trash2 size={13} />
            {t("apps.uninstallNative")}
          </Button>
        </>
      }
    >
      <DetailField label={t("apps.size")}>
        <span className="mono text-[18px] font-semibold text-accent">
          {app.sizeSource === "unknown" ? t("common.notAvailable") : formatBytes(app.sizeBytes)}
        </span>
        <span className="ml-2 text-[12px] text-fg-muted">
          (
          {app.sizeSource === "measured"
            ? t("apps.measuredOnDisk")
            : app.sizeSource === "estimated"
              ? t("apps.estimatedByRegistry")
              : t("apps.restrictedAccess")}
          )
        </span>
      </DetailField>
      {app.version && (
        <DetailField label={t("apps.version")}>
          <span className="mono">{app.version}</span>
        </DetailField>
      )}
      {app.installLocation && (
        <DetailField label={t("apps.installFolder")}>
          <div className="p-2.5 rounded-[8px] bg-canvas border border-border-default">
            <PathDisplay path={app.installLocation} maxChars={90} />
          </div>
        </DetailField>
      )}
      {app.uninstallString && (
        <DetailField label={t("apps.uninstallCommand")}>
          <div className="p-2.5 rounded-[8px] bg-canvas border border-border-default mono text-[11.5px] text-fg-secondary break-all">
            {app.uninstallString}
          </div>
        </DetailField>
      )}
    </DetailDrawer>
  );
}
