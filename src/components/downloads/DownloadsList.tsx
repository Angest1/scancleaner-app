import { useVirtualizer } from "@tanstack/react-virtual";
import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { useEntrance } from "../../hooks/useEntrance";
import { previewRow } from "../../hooks/useQuickLook";
import { formatBytes, formatUnixTs } from "../../lib/format";
import type { DownloadItem } from "../../lib/ipcDownloads";
import { Badge } from "../ui/Badge";
import { Card } from "../ui/Card";
import { PathDisplay } from "../ui/PathDisplay";

interface DownloadsListProps {
  items: DownloadItem[];
  chosen: Set<string>;
  onToggle: (path: string) => void;
}

export function DownloadsList({ items, chosen, onToggle }: DownloadsListProps) {
  const { t } = useTranslation();
  const parentRef = useRef<HTMLDivElement>(null);
  const rowsIn = useEntrance(items.length > 0, "downloads");
  const virtualizer = useVirtualizer({
    count: items.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 48,
    overscan: 10,
    initialRect: { width: 800, height: 600 },
  });

  return (
    <Card padded={false} className="overflow-hidden">
      <div ref={parentRef} className="h-[560px] overflow-auto">
        <div className={`relative ${rowsIn}`} style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((row) => {
            const item = items[row.index];
            return (
              <div
                key={item.path}
                {...previewRow(item.path)}
                className="absolute inset-x-0 top-0 flex items-center gap-3 px-3.5 text-[12.5px] border-b border-border-subtle"
                style={{ height: row.size, transform: `translateY(${row.start}px)` }}
              >
                <input
                  type="checkbox"
                  className="accent-accent w-4 h-4 shrink-0"
                  checked={chosen.has(item.path)}
                  disabled={!item.deletable}
                  title={item.deletable ? undefined : t("downloads.hint.browserOpen")}
                  aria-label={t("downloads.select", { path: item.path })}
                  onChange={() => onToggle(item.path)}
                />
                <Badge tone="neutral">{t(`downloads.group.${item.group}`)}</Badge>
                <div className="min-w-0 flex-1">
                  <PathDisplay path={item.path} maxChars={96} />
                </div>
                {item.installed && <Badge tone="accent">{t("downloads.installed")}</Badge>}
                {item.extracted && <Badge tone="accent">{t("downloads.extracted")}</Badge>}
                <Badge tone={item.level === "seguro" ? "success" : "warning"}>
                  {t(`downloads.level.${item.level}`)}
                </Badge>
                <span className="mono text-fg-secondary shrink-0 tabular-nums w-[72px] text-right">
                  {formatBytes(item.size)}
                </span>
                <span className="mono text-fg-secondary shrink-0 tabular-nums">
                  {formatUnixTs(item.modifiedTs)}
                </span>
              </div>
            );
          })}
        </div>
      </div>
    </Card>
  );
}
