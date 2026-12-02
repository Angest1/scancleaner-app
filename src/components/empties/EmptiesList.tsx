import { useVirtualizer } from "@tanstack/react-virtual";
import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { useEntrance } from "../../hooks/useEntrance";
import { previewRow } from "../../hooks/useQuickLook";
import { formatUnixTs } from "../../lib/format";
import type { EmptyItem } from "../../lib/ipcEmpties";
import { Badge } from "../ui/Badge";
import { Card } from "../ui/Card";
import { PathDisplay } from "../ui/PathDisplay";

interface EmptiesListProps {
  items: EmptyItem[];
  chosen: Set<string>;
  onToggle: (path: string) => void;
}

export function EmptiesList({ items, chosen, onToggle }: EmptiesListProps) {
  const { t } = useTranslation();
  const parentRef = useRef<HTMLDivElement>(null);
  const rowsIn = useEntrance(items.length > 0, "empties");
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
                {...(item.kind === "file" ? previewRow(item.path) : {})}
                className="absolute inset-x-0 top-0 flex items-center gap-3 px-3.5 text-[12.5px] border-b border-border-subtle"
                style={{ height: row.size, transform: `translateY(${row.start}px)` }}
              >
                <input
                  type="checkbox"
                  className="accent-accent w-4 h-4 shrink-0"
                  checked={chosen.has(item.path)}
                  disabled={!item.deletable}
                  title={
                    item.deletable
                      ? undefined
                      : t(item.kind === "link" ? "empties.hint.link" : "empties.hint.unavailable")
                  }
                  aria-label={t("empties.select", { path: item.path })}
                  onChange={() => onToggle(item.path)}
                />
                <Badge tone={item.state === "unavailable" ? "warning" : "neutral"}>
                  {t(`empties.kind.${item.kind}`)}
                </Badge>
                <div className="min-w-0 flex-1">
                  <PathDisplay path={item.path} maxChars={96} />
                  {item.target && (
                    <div className="mono text-[11.5px] text-fg-secondary truncate">
                      {t("empties.pointsTo", { target: item.target })}
                    </div>
                  )}
                </div>
                {item.state !== "empty" && (
                  <Badge tone={item.state === "broken" ? "danger" : "warning"}>
                    {t(`empties.state.${item.state}`)}
                  </Badge>
                )}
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
