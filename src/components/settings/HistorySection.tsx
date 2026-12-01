import { TrendingUp } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { HistorySettings } from "../../lib/ipcTypes";
import { Card } from "../ui/Card";
import { NumberField } from "../ui/FormFields";

interface HistorySectionProps {
  value: HistorySettings;
  onChange: (next: HistorySettings) => void;
}

const LIMITS: Record<keyof HistorySettings, [number, number]> = {
  thresholdMb: [1, 1_000_000],
  maxDepth: [1, 12],
  dailyDays: [1, 365],
  weeklyMonths: [0, 36],
};

/** Numbers are saved when the user leaves a field, and only if they are valid. */
export function HistorySection({ value, onChange }: HistorySectionProps) {
  const { t } = useTranslation();
  const [draft, setDraft] = useState<Record<keyof HistorySettings, number | null>>(value);
  useEffect(() => setDraft(value), [value]);

  const commit = () => {
    const valid = (Object.keys(LIMITS) as (keyof HistorySettings)[]).every((k) => {
      const n = draft[k];
      return n !== null && n >= LIMITS[k][0] && n <= LIMITS[k][1];
    });
    if (!valid) setDraft(value);
    else if ((Object.keys(LIMITS) as (keyof HistorySettings)[]).some((k) => draft[k] !== value[k]))
      onChange(draft as HistorySettings);
  };
  const field = (key: keyof HistorySettings, label: string, unit: string) => (
    <NumberField
      label={t(label)}
      unit={unit}
      min={LIMITS[key][0]}
      max={LIMITS[key][1]}
      value={draft[key]}
      onChange={(n) => setDraft({ ...draft, [key]: n })}
    />
  );

  return (
    <Card className="flex flex-col gap-3">
      <div className="flex items-start gap-3">
        <div className="w-10 h-10 rounded-[12px] bg-accent-soft border border-accent-border grid place-items-center text-accent shrink-0">
          <TrendingUp size={18} aria-hidden="true" />
        </div>
        <div>
          <h2 className="m-0 text-[15px] font-semibold text-fg-primary">
            {t("settings.history.title")}
          </h2>
          <p className="m-0 mt-1 text-[12.5px] text-fg-secondary text-pretty max-w-[62ch]">
            {t("settings.history.hint")}
          </p>
        </div>
      </div>
      <fieldset
        aria-label={t("settings.history.title")}
        className="m-0 p-0 border-0 flex items-center flex-wrap gap-x-5 gap-y-2"
        onBlur={commit}
      >
        {field("thresholdMb", "settings.history.threshold", "MB")}
        {field("maxDepth", "settings.history.depth", "")}
        {field("dailyDays", "settings.history.daily", t("settings.history.days"))}
        {field("weeklyMonths", "settings.history.weekly", t("settings.history.months"))}
      </fieldset>
    </Card>
  );
}
