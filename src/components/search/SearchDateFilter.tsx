import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { RelativeSpan, RelativeUnit, SearchQuery } from "../../lib/ipc";
import { RELATIVE_UNITS, dayEnd, dayStart, toDay } from "../../lib/searchModel";
import { INPUT_CLASS } from "../ui/FormFields";

type DateMode = "any" | "within" | "older" | "between";

function modeOf(m: SearchQuery["modified"]): DateMode {
  if (m.within) return "within";
  if (m.olderThan) return "older";
  if (m.after !== null || m.before !== null) return "between";
  return "any";
}

const PRESETS: { id: string; mode: "within" | "older"; span: RelativeSpan }[] = [
  { id: "last24h", mode: "within", span: { amount: 24, unit: "hours" } },
  { id: "last7d", mode: "within", span: { amount: 7, unit: "days" } },
  { id: "older1y", mode: "older", span: { amount: 1, unit: "years" } },
];

const EMPTY: SearchQuery["modified"] = { after: null, before: null, within: null, olderThan: null };

/**
 * Date of last modification: relative ("last 24 hours", "more than 1 year") or between two days.
 * Mount it again (`key`) to load the fields from the query.
 */
export function SearchDateFilter({
  query,
  onChange,
}: {
  query: SearchQuery;
  onChange: (modified: SearchQuery["modified"]) => void;
}) {
  const { t } = useTranslation();
  const m = query.modified;
  const [mode, setMode] = useState<DateMode>(() => modeOf(m));
  const [amount, setAmount] = useState(() => (m.within ?? m.olderThan)?.amount ?? 1);
  const [unit, setUnit] = useState<RelativeUnit>(() => (m.within ?? m.olderThan)?.unit ?? "days");
  const [from, setFrom] = useState(() => toDay(m.after));
  const [to, setTo] = useState(() => toDay(m.before));
  const emit = (next: {
    mode: DateMode;
    amount: number;
    unit: RelativeUnit;
    from: string;
    to: string;
  }) => {
    const span = { amount: next.amount, unit: next.unit };
    if (next.mode === "within") onChange({ ...EMPTY, within: span });
    else if (next.mode === "older") onChange({ ...EMPTY, olderThan: span });
    else if (next.mode === "between") {
      onChange({
        ...EMPTY,
        after: next.from ? dayStart(next.from) : null,
        before: next.to ? dayEnd(next.to) : null,
      });
    } else onChange(EMPTY);
  };
  const current = { mode, amount, unit, from, to };
  const set = (patch: Partial<typeof current>) => {
    const next = { ...current, ...patch };
    setMode(next.mode);
    setAmount(next.amount);
    setUnit(next.unit);
    setFrom(next.from);
    setTo(next.to);
    emit(next);
  };
  const relative = mode === "within" || mode === "older";

  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-2 flex-wrap">
        <select
          aria-label={t("search.filter.date")}
          value={mode}
          onChange={(e) => set({ mode: e.target.value as DateMode })}
          className={`${INPUT_CLASS} min-w-[150px]`}
        >
          <option value="any">{t("search.date.any")}</option>
          <option value="within">{t("search.date.within")}</option>
          <option value="older">{t("search.date.older")}</option>
          <option value="between">{t("search.date.between")}</option>
        </select>
        {relative && (
          <>
            <input
              type="number"
              min={1}
              max={100000}
              aria-label={t("search.date.amount")}
              value={amount}
              onChange={(e) =>
                set({ amount: Math.max(1, Math.round(Number(e.target.value)) || 1) })
              }
              className={`${INPUT_CLASS} w-[72px] mono`}
            />
            <select
              aria-label={t("search.date.unit")}
              value={unit}
              onChange={(e) => set({ unit: e.target.value as RelativeUnit })}
              className={`${INPUT_CLASS} min-w-[104px]`}
            >
              {RELATIVE_UNITS.map((u) => (
                <option key={u} value={u}>
                  {t(`search.unit.${u}`, { count: amount })}
                </option>
              ))}
            </select>
          </>
        )}
        {mode === "between" && (
          <>
            <input
              type="date"
              aria-label={t("search.date.from")}
              value={from}
              max={to || undefined}
              onChange={(e) => set({ from: e.target.value })}
              className={INPUT_CLASS}
            />
            <input
              type="date"
              aria-label={t("search.date.to")}
              value={to}
              min={from || undefined}
              onChange={(e) => set({ to: e.target.value })}
              className={INPUT_CLASS}
            />
          </>
        )}
      </div>
      <div className="flex items-center gap-1.5 flex-wrap">
        {PRESETS.map((p) => (
          <button
            key={p.id}
            type="button"
            onClick={() => set({ mode: p.mode, amount: p.span.amount, unit: p.span.unit })}
            className="h-6.5 px-2.5 rounded-full text-[11.5px] font-medium border border-border-default bg-canvas text-fg-secondary hover:text-fg-primary cursor-pointer transition-colors"
          >
            {t(`search.date.preset.${p.id}`)}
          </button>
        ))}
      </div>
    </div>
  );
}
