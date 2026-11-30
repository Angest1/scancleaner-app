import { useTranslation } from "react-i18next";
import { formatPercent } from "../../lib/format";
import type { ScanProgress } from "../../lib/ipc";

/** Real advance of a scan. Without a measurable one it moves, but shows no figure. */
export function ScanProgressBar({ progress }: { progress: ScanProgress | null }) {
  const { t } = useTranslation();
  const ratio = progress?.progressRatio ?? null;
  const pct = ratio === null ? null : Math.max(0, Math.min(99, Math.round(ratio * 100)));
  return (
    <div className="flex items-center gap-3">
      <div
        role="progressbar"
        tabIndex={0}
        aria-label={t("splash.progress")}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={pct ?? undefined}
        className="flex-1 h-2 rounded-full bg-elevated overflow-hidden"
      >
        {pct === null ? (
          <div className="h-full w-2/5 rounded-full bg-accent animate-scan-bar" />
        ) : (
          <div
            className="h-full w-full rounded-full bg-accent sc-progress-fill"
            style={{ transform: `scaleX(${pct / 100})` }}
          />
        )}
      </div>
      {pct !== null && (
        <span className="mono text-[12px] text-fg-secondary tabular shrink-0">
          {formatPercent(pct)}
        </span>
      )}
    </div>
  );
}
