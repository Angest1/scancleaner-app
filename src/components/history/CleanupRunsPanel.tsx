import { ChevronDown, History } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useEntrance } from "../../hooks/useEntrance";
import { formatBytes } from "../../lib/format";
import type { CleanupRun } from "../../lib/ipcScheduledTypes";
import { categoryLabel } from "../../lib/labels";
import { tx } from "../../lib/messages";
import { OUTCOME, formatDateTime } from "../../lib/scheduledFormat";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { Collapse } from "../ui/Collapse";
import { EmptyState } from "../ui/Feedback";
import { SegmentedControl } from "../ui/SegmentedControl";

type OriginFilter = "todas" | "manual" | "programado";

const PAGE_SIZE = 50;

interface CleanupRunsPanelProps {
  runs: CleanupRun[];
  loading: boolean;
  openRunId: string | null;
  onReview: () => void;
}

export function CleanupRunsPanel({ runs, loading, openRunId, onReview }: CleanupRunsPanelProps) {
  const { t } = useTranslation();
  const [filter, setFilter] = useState<OriginFilter>("todas");
  const [openId, setOpenId] = useState<string | null>(openRunId);
  const [limit, setLimit] = useState(PAGE_SIZE);
  const openRef = useRef<HTMLDivElement>(null);

  const filtered = runs.filter((r) => filter === "todas" || r.origen === filter);
  const targetIndex = openRunId ? filtered.findIndex((r) => r.runId === openRunId) : -1;
  const visible = filtered.slice(0, Math.max(limit, targetIndex + 1));

  const rowsIn = useEntrance(visible.length > 0, filter);

  useEffect(() => {
    if (targetIndex >= 0) openRef.current?.scrollIntoView?.({ block: "nearest" });
  }, [targetIndex]);

  return (
    <section aria-label={t("history.runs.title")} className="sc-stagger flex flex-col gap-3">
      <div className="flex items-center justify-between flex-wrap gap-2">
        <h2 className="m-0 text-[14px] font-semibold text-fg-primary">{t("history.runs.title")}</h2>
        <SegmentedControl
          ariaLabel={t("history.runs.filter")}
          value={filter}
          onChange={setFilter}
          options={[
            { value: "todas", label: t("history.runs.all") },
            { value: "manual", label: t("history.runs.manual") },
            { value: "programado", label: t("history.runs.scheduled") },
          ]}
        />
      </div>

      {visible.length === 0 ? (
        !loading && (
          <EmptyState
            icon={<History size={18} />}
            title={t("history.runs.empty")}
            description={t("history.runs.emptyHint")}
          />
        )
      ) : (
        <Card
          key={filter}
          padded={false}
          className={`${rowsIn} overflow-hidden divide-y divide-border-subtle`}
        >
          {visible.map((run) => (
            <div key={run.runId} ref={run.runId === openRunId ? openRef : undefined}>
              <RunRow
                run={run}
                open={openId === run.runId}
                onToggle={() => setOpenId((id) => (id === run.runId ? null : run.runId))}
                onReview={onReview}
              />
            </div>
          ))}
        </Card>
      )}
      {filtered.length > visible.length && (
        <Button className="self-center" onClick={() => setLimit((n) => n + PAGE_SIZE)}>
          {t("history.runs.showMore")}
        </Button>
      )}
    </section>
  );
}

function RunRow({
  run,
  open,
  onToggle,
  onReview,
}: {
  run: CleanupRun;
  open: boolean;
  onToggle: () => void;
  onReview: () => void;
}) {
  const { t } = useTranslation();
  const outcome = OUTCOME[run.outcome];
  const real = run.realFreedBytes ?? run.freedBytes;
  return (
    <div>
      <button
        type="button"
        aria-expanded={open}
        onClick={onToggle}
        className="w-full text-left cursor-pointer bg-transparent border-0 px-3.5 py-2.5 grid grid-cols-[minmax(0,1fr)_auto_16px] sm:grid-cols-[minmax(0,1fr)_110px_110px_112px_16px] items-center gap-3 text-[12.5px] hover:bg-elevated/55 transition-colors"
      >
        <span className="min-w-0">
          <span className="block text-fg-primary tabular truncate">{formatDateTime(run.date)}</span>
          <span className="block text-[11.5px] text-fg-secondary truncate">
            {run.origen === "programado"
              ? t("history.runs.scheduledOne")
              : t("history.runs.manualOne")}
            {run.profileName ? ` · ${tx(run.profileName)}` : ""}
            {run.elevated ? ` · ${t("history.runs.elevated")}` : ""}
          </span>
        </span>
        <span className="hidden sm:block text-right">
          <span className="block text-[11px] text-fg-secondary">{t("history.runs.estimated")}</span>
          <span className="mono text-fg-secondary">{formatBytes(run.estimatedBytes)}</span>
        </span>
        <span className="text-right">
          <span className="block text-[11px] text-fg-secondary">{t("history.runs.real")}</span>
          <span className="mono font-medium text-fg-primary">{formatBytes(real)}</span>
        </span>
        <span className="hidden sm:flex justify-end">
          <Badge tone={outcome.tone}>{t(outcome.label)}</Badge>
        </span>
        <ChevronDown
          size={14}
          aria-hidden="true"
          className={`text-fg-secondary transition-transform duration-200 ease-[var(--ease-out)] ${open ? "rotate-180" : ""}`}
        />
      </button>
      <Collapse open={open}>
        {open && (
          <div className="px-3.5 pb-3.5 flex flex-col gap-2.5 text-[12px] text-fg-secondary">
            {run.reason && <p className="m-0 text-fg-primary">{tx(run.reason)}</p>}
            <p className="m-0 tabular">
              {t("history.runs.detail", {
                count: run.items,
                estimated: formatBytes(run.estimatedBytes),
                freed: formatBytes(run.freedBytes),
              })}
              {run.realFreedBytes !== null &&
                ` · ${t("history.runs.measured", { size: formatBytes(run.realFreedBytes) })}`}
            </p>
            {run.categories.length > 0 && (
              <div className="flex flex-wrap gap-1.5">
                {run.categories.map((c) => (
                  <Badge key={c.categoria}>
                    {categoryLabel(c.categoria)}: {formatBytes(c.bytes)}
                  </Badge>
                ))}
              </div>
            )}
            {run.skippedRules.length > 0 && (
              <DetailList
                title={t("history.runs.skippedRules")}
                items={run.skippedRules.map((r) => `${tx(r.nombre)}: ${tx(r.motivo)}`)}
              />
            )}
            {run.errors.length > 0 && (
              <DetailList title={t("history.runs.errors")} items={run.errors.map(tx)} danger />
            )}
            {run.reviewBytes > 0 && (
              <div className="flex items-center justify-between flex-wrap gap-2 rounded-[10px] bg-warning-soft border border-warning-border px-3 py-2">
                <span className="text-fg-primary">
                  {t("history.runs.toReview", { size: formatBytes(run.reviewBytes) })}
                </span>
                <Button size="sm" onClick={onReview}>
                  {t("history.runs.review")}
                </Button>
              </div>
            )}
          </div>
        )}
      </Collapse>
    </div>
  );
}

function DetailList({
  title,
  items,
  danger = false,
}: {
  title: string;
  items: string[];
  danger?: boolean;
}) {
  return (
    <div>
      <div className="font-medium text-fg-primary">{title}</div>
      <ul className={`m-0 mt-1 pl-4 list-disc break-words ${danger ? "text-danger-text" : ""}`}>
        {items.map((text) => (
          <li key={text}>{text}</li>
        ))}
      </ul>
    </div>
  );
}
