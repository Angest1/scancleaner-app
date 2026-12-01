import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { SearchQuery } from "../../lib/ipc";
import { SIZE_UNITS, type SizeUnit, bytesToField, parseSizeBytes } from "../../lib/searchModel";
import { INPUT_CLASS } from "../ui/FormFields";

interface Limit {
  text: string;
  unit: SizeUnit;
}

/** Something is typed and it is not a size: the filter would be ignored without a word. */
const isInvalid = (l: Limit) => l.text.trim() !== "" && parseSizeBytes(l.text, l.unit) === null;

function SizeBox({
  label,
  value,
  onChange,
}: {
  label: string;
  value: Limit;
  onChange: (next: Limit) => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="flex items-center gap-1.5">
      <input
        type="text"
        inputMode="decimal"
        aria-label={label}
        aria-invalid={isInvalid(value)}
        placeholder={label}
        value={value.text}
        onChange={(e) => onChange({ ...value, text: e.target.value })}
        className={`${INPUT_CLASS} w-[96px] mono`}
      />
      <select
        aria-label={t("search.filter.sizeUnit", { limit: label })}
        value={value.unit}
        onChange={(e) => onChange({ ...value, unit: e.target.value as SizeUnit })}
        className={`${INPUT_CLASS} w-[64px]`}
      >
        {SIZE_UNITS.map((u) => (
          <option key={u} value={u}>
            {u}
          </option>
        ))}
      </select>
    </div>
  );
}

/** Minimum and maximum size on disk. Mount it again (`key`) to load the fields from the query. */
export function SearchSizeFilter({
  query,
  onChange,
}: {
  query: SearchQuery;
  onChange: (patch: Partial<SearchQuery>) => void;
}) {
  const { t } = useTranslation();
  const [min, setMin] = useState<Limit>(() => bytesToField(query.minBytes));
  const [max, setMax] = useState<Limit>(() => bytesToField(query.maxBytes));

  const update = (nextMin: Limit, nextMax: Limit) => {
    setMin(nextMin);
    setMax(nextMax);
    onChange({
      minBytes: parseSizeBytes(nextMin.text, nextMin.unit),
      maxBytes: parseSizeBytes(nextMax.text, nextMax.unit),
    });
  };

  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center gap-2 flex-wrap">
        <SizeBox label={t("search.filter.minSize")} value={min} onChange={(v) => update(v, max)} />
        <span aria-hidden="true" className="text-fg-muted">
          –
        </span>
        <SizeBox label={t("search.filter.maxSize")} value={max} onChange={(v) => update(min, v)} />
      </div>
      {(isInvalid(min) || isInvalid(max)) && (
        <p role="alert" className="m-0 text-[12px] text-warning">
          {t("search.filter.sizeInvalid")}
        </p>
      )}
    </div>
  );
}
