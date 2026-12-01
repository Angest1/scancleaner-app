import { Bookmark, Trash2, X } from "lucide-react";
import { type FormEvent, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SavedSearch } from "../../lib/ipc";
import { Button } from "../ui/Button";
import { INPUT_CLASS } from "../ui/FormFields";

interface SavedSearchesProps {
  saved: SavedSearch[];
  /** The current query has something to save. */
  canSave: boolean;
  onApply: (search: SavedSearch) => void;
  onSave: (name: string) => Promise<void>;
  onDelete: (search: SavedSearch) => void;
}

/** Saved searches as chips, and a way to keep the one on screen under a name. */
export function SavedSearches({ saved, canSave, onApply, onSave, onDelete }: SavedSearchesProps) {
  const { t } = useTranslation();
  const [naming, setNaming] = useState(false);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const nameRef = useRef<HTMLInputElement>(null);

  // The box was just opened to type in it.
  useEffect(() => {
    if (naming) nameRef.current?.focus();
  }, [naming]);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!name.trim() || busy) return;
    setBusy(true);
    onSave(name.trim())
      .then(() => {
        setNaming(false);
        setName("");
      })
      .catch(() => {})
      .finally(() => setBusy(false));
  };

  if (saved.length === 0 && !canSave && !naming) return null;

  return (
    <section aria-label={t("search.saved.title")} className="flex items-center gap-2 flex-wrap">
      <Bookmark size={13} aria-hidden="true" className="text-fg-muted shrink-0" />
      {saved.map((s) => (
        <span
          key={s.id}
          className="inline-flex items-center rounded-full border border-border-default bg-canvas overflow-hidden"
        >
          <button
            type="button"
            onClick={() => onApply(s)}
            title={t("search.saved.apply", { name: s.name })}
            className="h-6.5 pl-2.5 pr-1.5 text-[11.5px] font-medium text-fg-secondary hover:text-accent bg-transparent border-0 cursor-pointer transition-colors max-w-[200px] truncate"
          >
            {s.name}
          </button>
          <button
            type="button"
            onClick={() => onDelete(s)}
            aria-label={t("search.saved.delete", { name: s.name })}
            title={t("search.saved.delete", { name: s.name })}
            className="h-6.5 w-6 grid place-items-center text-fg-muted hover:text-danger bg-transparent border-0 cursor-pointer transition-colors"
          >
            <Trash2 size={11} />
          </button>
        </span>
      ))}
      {saved.length === 0 && !naming && (
        <span className="text-[11.5px] text-fg-muted">{t("search.saved.empty")}</span>
      )}
      {naming ? (
        <form onSubmit={submit} className="inline-flex items-center gap-1.5">
          <input
            ref={nameRef}
            type="text"
            aria-label={t("search.saved.namePlaceholder")}
            placeholder={t("search.saved.namePlaceholder")}
            maxLength={60}
            value={name}
            onChange={(e) => setName(e.target.value)}
            className={`${INPUT_CLASS} w-[190px]`}
          />
          <Button type="submit" size="sm" variant="primary" disabled={busy || !name.trim()}>
            {t("search.saved.confirm")}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => setNaming(false)}
            aria-label={t("common.cancel")}
          >
            <X size={13} />
          </Button>
        </form>
      ) : (
        <Button size="sm" disabled={!canSave} onClick={() => setNaming(true)}>
          {t("search.saved.save")}
        </Button>
      )}
    </section>
  );
}
