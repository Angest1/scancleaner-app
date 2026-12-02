import { ChevronDown, ChevronUp, ExternalLink, FolderOpen, X } from "lucide-react";
import { type KeyboardEvent, useEffect, useId, useRef } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { useQuickLook } from "../../hooks/useQuickLook";
import { api } from "../../lib/ipc";
import { Button } from "../ui/Button";
import { AlertBanner } from "../ui/Feedback";
import { PreviewBody } from "./PreviewBody";

const FOCUSABLE = "button:not([disabled]), a[href], input, [tabindex]:not([tabindex='-1'])";

/** The quick look: Space opens it from a list, arrows change file and Esc closes only this. */
export function QuickLookPanel() {
  const { t } = useTranslation();
  const ql = useQuickLook();
  const titleId = useId();
  const boxRef = useRef<HTMLDialogElement>(null);
  const open = ql.path !== null;

  // Focus goes in when it opens; the provider hands it back to the row when it closes.
  useEffect(() => {
    if (open) boxRef.current?.querySelector<HTMLElement>("[data-close]")?.focus();
  }, [open]);

  if (!ql.path) return null;
  const path = ql.path;
  const name = ql.data?.name ?? path.split(/[\\/]/).pop() ?? path;
  const cloud = ql.data?.kind === "cloud" || ql.data?.kind === "unsupported";
  const openBlocked = !ql.data || !ql.data.canOpen;

  const trap = (e: KeyboardEvent) => {
    if (e.key !== "Tab") return;
    const items = Array.from(boxRef.current?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? []);
    if (items.length === 0) return;
    const first = items[0];
    const last = items[items.length - 1];
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  };

  return createPortal(
    <div
      className="fixed inset-0 z-100 flex items-center justify-center bg-black/50 p-4 sm:p-6 animate-backdrop-in"
      onClick={(e) => {
        if (e.target === e.currentTarget) ql.close();
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") ql.close();
      }}
    >
      <dialog
        ref={boxRef}
        open
        aria-modal="true"
        aria-labelledby={titleId}
        onKeyDown={trap}
        className="relative mx-auto my-0 p-0 border-0 w-full max-w-[720px] max-h-[86vh] bg-tile text-fg-primary rounded-[16px] flex flex-col overflow-hidden animate-modal-in"
        style={{ boxShadow: "var(--shadow-floating)" }}
      >
        <div className="px-5 py-3 border-b border-border-subtle flex items-center gap-2">
          <div className="min-w-0 flex-1">
            <h2 id={titleId} className="m-0 text-[15px] font-semibold truncate" title={name}>
              {name}
            </h2>
            <p className="m-0 mt-0.5 text-[11.5px] text-fg-secondary">
              {t("preview.title")}
              {ql.position && ` · ${t("preview.position", ql.position)}`} · {t("preview.keys")}
            </p>
          </div>
          <Button
            variant="ghost"
            size="icon"
            onClick={() => ql.step(-1)}
            aria-label={t("preview.previous")}
          >
            <ChevronUp size={15} />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            onClick={() => ql.step(1)}
            aria-label={t("preview.next")}
          >
            <ChevronDown size={15} />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            data-close
            onClick={ql.close}
            aria-label={t("common.closeDialog")}
          >
            <X size={15} />
          </Button>
        </div>
        <div
          className="p-5 overflow-auto overscroll-contain flex flex-col gap-3.5"
          aria-live="polite"
        >
          {ql.error && <AlertBanner tone="danger">{ql.error}</AlertBanner>}
          {ql.loading && <p className="m-0 text-[12.5px] text-fg-muted">{t("preview.loading")}</p>}
          {ql.data && <PreviewBody data={ql.data} />}
        </div>
        <div className="px-5 py-3 border-t border-border-subtle bg-elevated/70 flex items-center justify-end gap-2">
          <Button onClick={() => void api.openInExplorer(path).catch(() => undefined)}>
            <FolderOpen size={14} aria-hidden="true" />
            {t("preview.reveal")}
          </Button>
          <Button
            variant="primary"
            disabled={openBlocked}
            title={
              openBlocked && ql.data
                ? t(cloud ? "preview.openCloud" : "preview.openBlocked")
                : undefined
            }
            onClick={ql.openDefault}
          >
            <ExternalLink size={14} aria-hidden="true" />
            {t("preview.open")}
          </Button>
        </div>
      </dialog>
    </div>,
    document.body,
  );
}
