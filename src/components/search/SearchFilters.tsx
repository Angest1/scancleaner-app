import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SearchKind, SearchQuery, TypeCategoryKey } from "../../lib/ipc";
import { TYPE_CATEGORIES, splitList } from "../../lib/searchModel";
import { INPUT_CLASS } from "../ui/FormFields";
import { SegmentedControl } from "../ui/SegmentedControl";
import { SearchDateFilter } from "./SearchDateFilter";
import { SearchSizeFilter } from "./SearchSizeFilter";

interface SearchFiltersProps {
  query: SearchQuery;
  /** Drives that have an index, for the drive selector. */
  drives: string[];
  onChange: (patch: Partial<SearchQuery>) => void;
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <fieldset className="m-0 p-0 border-0 min-w-0 flex flex-col gap-1.5">
      <legend className="p-0 mb-1.5 text-[11.5px] font-semibold text-fg-muted uppercase tracking-[0.04em]">
        {label}
      </legend>
      {children}
    </fieldset>
  );
}

/** `null` is "either", `true` "yes" and `false` "no". */
function TriState({
  label,
  value,
  onChange,
}: {
  label: string;
  value: boolean | null;
  onChange: (next: boolean | null) => void;
}) {
  const { t } = useTranslation();
  const current = value === null ? "any" : value ? "yes" : "no";
  return (
    <select
      aria-label={label}
      value={current}
      onChange={(e) => onChange(e.target.value === "any" ? null : e.target.value === "yes")}
      className={`${INPUT_CLASS} min-w-[140px]`}
    >
      <option value="any">{t("search.tri.any")}</option>
      <option value="yes">{t("search.tri.yes")}</option>
      <option value="no">{t("search.tri.no")}</option>
    </select>
  );
}

/**
 * The filters of the search. The text boxes keep what is typed (`log, ` has to survive) and give
 * the query the clean lists; mount it again with another `key` to load them from a query.
 */
export function SearchFilters({ query, drives, onChange }: SearchFiltersProps) {
  const { t } = useTranslation();
  const [extensions, setExtensions] = useState(() => query.extensions.join(", "));
  const [include, setInclude] = useState(() => query.pathInclude.join("\n"));
  const [exclude, setExclude] = useState(() => query.pathExclude.join("\n"));

  const toggleCategory = (c: TypeCategoryKey) =>
    onChange({
      categories: query.categories.includes(c)
        ? query.categories.filter((x) => x !== c)
        : [...query.categories, c],
    });

  const kindOptions: { value: SearchKind; label: string }[] = [
    { value: "any", label: t("search.kind.any") },
    { value: "file", label: t("search.kind.file") },
    { value: "folder", label: t("search.kind.folder") },
  ];

  return (
    <div className="grid gap-x-6 gap-y-4 md:grid-cols-2 p-3.5 rounded-[12px] bg-canvas/60 border border-border-subtle">
      <Field label={t("search.filter.type")}>
        <SegmentedControl
          ariaLabel={t("search.filter.type")}
          value={query.kind}
          onChange={(kind) => onChange({ kind })}
          options={kindOptions}
        />
      </Field>

      <Field label={t("search.filter.drive")}>
        <select
          aria-label={t("search.filter.drive")}
          value={query.driveRoot ?? ""}
          onChange={(e) => onChange({ driveRoot: e.target.value || null })}
          className={`${INPUT_CLASS} max-w-[220px]`}
        >
          <option value="">{t("search.filter.allDrives")}</option>
          {drives.map((d) => (
            <option key={d} value={d}>
              {d}
            </option>
          ))}
        </select>
      </Field>

      <Field label={t("search.filter.extensions")}>
        <input
          type="text"
          aria-label={t("search.filter.extensions")}
          placeholder={t("search.filter.extensionsHint")}
          value={extensions}
          onChange={(e) => {
            setExtensions(e.target.value);
            onChange({ extensions: splitList(e.target.value) });
          }}
          className={`${INPUT_CLASS} mono`}
        />
      </Field>

      <Field label={t("search.filter.size")}>
        <SearchSizeFilter query={query} onChange={onChange} />
      </Field>

      <div className="md:col-span-2">
        <Field label={t("search.filter.categories")}>
          <div className="flex flex-wrap gap-1.5">
            {TYPE_CATEGORIES.map((c) => {
              const on = query.categories.includes(c);
              return (
                <button
                  key={c}
                  type="button"
                  aria-pressed={on}
                  onClick={() => toggleCategory(c)}
                  className={`h-7 px-2.5 rounded-full text-[12px] font-medium border cursor-pointer transition-colors ${
                    on
                      ? "bg-accent-soft text-accent border-accent-border"
                      : "bg-canvas text-fg-secondary border-border-default hover:text-fg-primary"
                  }`}
                >
                  {t(`categories.type.${c}`)}
                </button>
              );
            })}
          </div>
        </Field>
      </div>

      <Field label={t("search.filter.modified")}>
        <SearchDateFilter query={query} onChange={(modified) => onChange({ modified })} />
      </Field>

      <div className="grid grid-cols-2 gap-3">
        <Field label={t("search.filter.cloud")}>
          <TriState
            label={t("search.filter.cloud")}
            value={query.cloud}
            onChange={(cloud) => onChange({ cloud })}
          />
        </Field>
        <Field label={t("search.filter.compressed")}>
          <TriState
            label={t("search.filter.compressed")}
            value={query.compressed}
            onChange={(compressed) => onChange({ compressed })}
          />
        </Field>
        <Field label={t("search.filter.hidden")}>
          <TriState
            label={t("search.filter.hidden")}
            value={query.hidden}
            onChange={(hidden) => onChange({ hidden })}
          />
        </Field>
        <Field label={t("search.filter.system")}>
          <TriState
            label={t("search.filter.system")}
            value={query.system}
            onChange={(system) => onChange({ system })}
          />
        </Field>
      </div>

      <Field label={t("search.filter.pathInclude")}>
        <textarea
          aria-label={t("search.filter.pathInclude")}
          placeholder={t("search.filter.pathHint")}
          rows={2}
          value={include}
          onChange={(e) => {
            setInclude(e.target.value);
            onChange({ pathInclude: splitList(e.target.value, /\n+/) });
          }}
          className={`${INPUT_CLASS} h-auto py-1.5 mono resize-y`}
        />
      </Field>

      <Field label={t("search.filter.pathExclude")}>
        <textarea
          aria-label={t("search.filter.pathExclude")}
          placeholder={t("search.filter.pathHint")}
          rows={2}
          value={exclude}
          onChange={(e) => {
            setExclude(e.target.value);
            onChange({ pathExclude: splitList(e.target.value, /\n+/) });
          }}
          className={`${INPUT_CLASS} h-auto py-1.5 mono resize-y`}
        />
      </Field>
    </div>
  );
}
