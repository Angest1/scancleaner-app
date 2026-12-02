import { useTranslation } from "react-i18next";
import { formatBytes } from "../../lib/format";
import { type HistoryPoint, formatSnapshotDate } from "../../lib/ipcHistory";

const W = 560;
const H = 178;
const PAD = { l: 62, r: 14, t: 16, b: 26 };

/** Used space of one drive over time. A diamond marks the snapshots taken before a cleanup. */
export function UsageChart({ points, drive }: { points: HistoryPoint[]; drive: string }) {
  const { t, i18n } = useTranslation();
  if (points.length < 2) return null;

  const first = points[0].takenAt;
  const span = Math.max(1, points[points.length - 1].takenAt - first);
  const values = points.map((p) => p.usedBytes);
  const min = Math.min(...values);
  const max = Math.max(...values);
  const pad = Math.max((max - min) * 0.15, max * 0.02, 1);
  const lo = Math.max(0, min - pad);
  const range = Math.max(1, max + pad - lo);
  const plotW = W - PAD.l - PAD.r;
  const plotH = H - PAD.t - PAD.b;
  const xy = points.map((p) => ({
    x: PAD.l + ((p.takenAt - first) / span) * plotW,
    y: PAD.t + plotH - ((p.usedBytes - lo) / range) * plotH,
    p,
  }));
  const line = xy.map((v, i) => `${i ? "L" : "M"}${v.x.toFixed(1)},${v.y.toFixed(1)}`).join(" ");
  const date = (s: number) => formatSnapshotDate(s, i18n.language);

  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between flex-wrap gap-2 text-[12px] text-fg-secondary">
        <span>{t("changes.chart.title")}</span>
        <span className="inline-flex items-center gap-3">
          <span className="inline-flex items-center gap-1.5">
            <svg width="10" height="10" aria-hidden="true">
              <circle cx="5" cy="5" r="3.5" fill="var(--surface-tile)" stroke="var(--accent)" />
            </svg>
            {t("changes.chart.daily")}
          </span>
          <span className="inline-flex items-center gap-1.5">
            <svg width="10" height="10" aria-hidden="true">
              <path d="M5 0.5 9.5 5 5 9.5 0.5 5Z" fill="var(--warning)" />
            </svg>
            {t("changes.chart.cleanup")}
          </span>
        </span>
      </div>
      <svg
        viewBox={`0 0 ${W} ${H}`}
        className="w-full h-auto max-h-[195px] overflow-visible"
        role="img"
        aria-label={t("changes.chart.label", { drive })}
      >
        {[0, 0.5, 1].map((level) => {
          const y = PAD.t + plotH * (1 - level);
          return (
            <g key={level}>
              <line
                x1={PAD.l}
                y1={y}
                x2={W - PAD.r}
                y2={y}
                stroke="var(--border-subtle)"
                strokeDasharray="3 3"
              />
              <text
                x={PAD.l - 8}
                y={y + 3.5}
                textAnchor="end"
                fill="var(--text-muted)"
                fontSize="10"
                fontFamily="JetBrains Mono, monospace"
              >
                {formatBytes(lo + range * level)}
              </text>
            </g>
          );
        })}
        <path
          d={line}
          fill="none"
          stroke="var(--accent)"
          strokeWidth="2.2"
          strokeLinejoin="round"
        />
        {xy.map(({ x, y, p }) => (
          <g key={`${p.takenAt}-${p.preClean}`}>
            {p.preClean ? (
              <path
                d={`M${x} ${y - 6}L${x + 6} ${y}L${x} ${y + 6}L${x - 6} ${y}Z`}
                fill="var(--warning)"
              />
            ) : (
              <circle
                cx={x}
                cy={y}
                r="3.5"
                fill="var(--surface-tile)"
                stroke="var(--accent)"
                strokeWidth="2"
              />
            )}
            <title>
              {t("changes.chart.point", { date: date(p.takenAt), size: formatBytes(p.usedBytes) })}
              {p.preClean ? ` (${t("changes.chart.cleanup")})` : ""}
            </title>
          </g>
        ))}
        {[xy[0], xy[xy.length - 1]].map((v, i) => (
          <text
            key={v.p.takenAt}
            x={v.x}
            y={H - 6}
            textAnchor={i === 0 ? "start" : "end"}
            fill="var(--text-muted)"
            fontSize="10"
          >
            {date(v.p.takenAt)}
          </text>
        ))}
      </svg>
    </div>
  );
}
