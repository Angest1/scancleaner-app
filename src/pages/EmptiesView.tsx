import { FolderX, Search, Trash2 } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { CleanupModal } from "../components/CleanupModal";
import { EmptiesList } from "../components/empties/EmptiesList";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { AlertBanner, EmptyState } from "../components/ui/Feedback";
import { useEmpties } from "../hooks/useEmpties";
import { tx } from "../lib/messages";

const MARKERS_KEY = "scancleaner.empties.markers";

function savedMarkers(): string | null {
  try {
    const saved = window.localStorage.getItem(MARKERS_KEY);
    return saved?.trim() ? saved : null;
  } catch {
    return null;
  }
}

function saveMarkers(text: string) {
  try {
    window.localStorage.setItem(MARKERS_KEY, text);
  } catch {
    // The list is only a convenience: without storage it starts from the default again.
  }
}

const toList = (text: string) =>
  text
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);

export function EmptiesView() {
  const { t } = useTranslation();
  const empties = useEmpties();
  const { result, scanning, error, chosen } = empties;
  const [markers, setMarkers] = useState<string | null>(savedMarkers);
  const shownMarkers = markers ?? result?.markers.join(", ") ?? "";
  const items = useMemo(() => result?.items ?? [], [result]);
  const counts = useMemo(() => {
    const out = { empty: 0, broken: 0, unavailable: 0 };
    for (const i of items) out[i.state] += 1;
    return out;
  }, [items]);

  const scan = () => {
    if (markers !== null) saveMarkers(markers);
    empties.scan(markers === null ? null : toList(markers));
  };

  return (
    <div className="sc-stagger flex flex-col gap-4">
      <div>
        <h1 className="m-0 text-[18px] font-semibold tracking-[-0.02em] text-fg-primary">
          {t("empties.title")}
        </h1>
        <p className="m-0 mt-1 text-[13px] text-fg-secondary text-pretty max-w-[72ch]">
          {t("empties.subtitle")}
        </p>
      </div>

      <Card className="flex flex-col gap-3">
        <label className="flex flex-col gap-1 text-[12.5px] text-fg-secondary">
          {t("empties.markers")}
          <input
            type="text"
            className="mono h-8.5 rounded-[9px] border border-border-default bg-tile px-3 text-[12.5px] text-fg-primary"
            value={shownMarkers}
            placeholder={t("empties.markersDefault")}
            onChange={(e) => setMarkers(e.target.value)}
          />
        </label>
        <div className="flex items-center gap-2">
          <Button variant="primary" disabled={scanning} onClick={scan}>
            <Search size={13} aria-hidden="true" />
            {t(scanning ? "empties.scanning" : "empties.scan")}
          </Button>
        </div>
      </Card>
      {error && <AlertBanner tone="danger">{tx(error)}</AlertBanner>}
      {result && result.skippedRoots.length > 0 && (
        <AlertBanner tone="warning">
          {t("empties.skipped", { count: result.skippedRoots.length })}
        </AlertBanner>
      )}

      {result && !scanning && items.length === 0 && (
        <EmptyState
          icon={<FolderX size={22} aria-hidden="true" />}
          title={t("empties.none")}
          description={t("empties.noneHint")}
        />
      )}

      {result && items.length > 0 && (
        <>
          <div className="text-[12.5px] text-fg-secondary">
            {t("empties.summary", counts)}{" "}
            {items.length < result.total && t("empties.truncated", { shown: items.length })}
          </div>
          {items.some((i) => i.kind === "link") && (
            <p className="m-0 text-[12.5px] text-fg-secondary">{t("empties.linksNote")}</p>
          )}
          <EmptiesList items={items} chosen={chosen} onToggle={empties.toggle} />
          <div className="flex items-center justify-between flex-wrap gap-3">
            <span className="text-[12.5px] text-fg-secondary" aria-live="polite">
              {t("empties.selected", { count: chosen.size })}
            </span>
            <div className="flex items-center gap-2">
              <Button
                size="sm"
                variant="ghost"
                disabled={chosen.size === 0}
                onClick={() => empties.setChosen(new Set())}
              >
                {t("common.deselectAll")}
              </Button>
              <Button
                variant="danger"
                disabled={chosen.size === 0 || scanning}
                onClick={() => empties.preview("recycle_bin")}
              >
                <Trash2 size={13} aria-hidden="true" />
                {t("empties.delete")}
              </Button>
            </div>
          </div>
        </>
      )}

      {empties.plan && (
        <CleanupModal
          plan={empties.plan}
          executing={empties.executing}
          result={empties.outcome}
          onChangeMode={empties.preview}
          onExecute={empties.execute}
          onClose={empties.close}
          confirmText={
            empties.plan.items.some((i) => i.category === "broken_link")
              ? t("empties.confirmLinks")
              : undefined
          }
        />
      )}
    </div>
  );
}
