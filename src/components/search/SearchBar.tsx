import { ChevronDown, Search, X } from "lucide-react";
import type { RefObject } from "react";
import { useTranslation } from "react-i18next";
import type { SearchNameMode, SearchQuery } from "../../lib/ipc";
import { Button } from "../ui/Button";
import { INPUT_CLASS } from "../ui/FormFields";

interface SearchBarProps {
  query: SearchQuery;
  filterCount: number;
  filtersOpen: boolean;
  filtersId: string;
  inputRef: RefObject<HTMLInputElement | null>;
  onNameChange: (name: SearchQuery["name"]) => void;
  onToggleFilters: () => void;
}

export function SearchBar({
  query,
  filterCount,
  filtersOpen,
  filtersId,
  inputRef,
  onNameChange,
  onToggleFilters,
}: SearchBarProps) {
  const { t } = useTranslation();
  const { text, mode } = query.name;
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center gap-2 flex-wrap">
        <div className="relative flex-1 min-w-[220px]">
          <Search
            size={14}
            aria-hidden="true"
            className="absolute left-3 top-1/2 -translate-y-1/2 text-fg-muted pointer-events-none"
          />
          <input
            ref={inputRef}
            type="text"
            role="searchbox"
            autoComplete="off"
            spellCheck={false}
            aria-label={t("search.placeholder")}
            placeholder={t("search.placeholder")}
            value={text}
            onChange={(e) => onNameChange({ text: e.target.value, mode })}
            className={`${INPUT_CLASS} w-full h-9 pl-9 pr-8 text-[13px]`}
          />
          {text !== "" && (
            <button
              type="button"
              aria-label={t("common.clearSearch")}
              onClick={() => {
                onNameChange({ text: "", mode });
                inputRef.current?.focus();
              }}
              className="absolute right-1.5 top-1/2 -translate-y-1/2 w-6 h-6 grid place-items-center rounded-[6px] bg-transparent border-0 text-fg-muted hover:text-fg-primary hover:bg-elevated cursor-pointer"
            >
              <X size={13} />
            </button>
          )}
        </div>
        <select
          aria-label={t("search.modeLabel")}
          value={mode}
          onChange={(e) => onNameChange({ text, mode: e.target.value as SearchNameMode })}
          className={`${INPUT_CLASS} h-9`}
        >
          <option value="contains">{t("search.mode.contains")}</option>
          <option value="wildcard">{t("search.mode.wildcard")}</option>
          <option value="regex">{t("search.mode.regex")}</option>
        </select>
        <Button
          aria-expanded={filtersOpen}
          aria-controls={filtersId}
          onClick={onToggleFilters}
          className="h-9"
        >
          {t("search.filters")}
          {filterCount > 0 && (
            <span className="mono text-[11px] px-1.5 py-0.5 rounded-full bg-accent-soft text-accent">
              {filterCount}
            </span>
          )}
          <ChevronDown
            size={13}
            aria-hidden="true"
            className={`transition-transform duration-200 ${filtersOpen ? "rotate-180" : ""}`}
          />
        </Button>
      </div>
      {mode === "wildcard" && (
        <p className="m-0 text-[11.5px] text-fg-muted">{t("search.wildcardHint")}</p>
      )}
    </div>
  );
}
