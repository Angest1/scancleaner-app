import { Download, Search, Trash2 } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { CleanupModal } from "../components/CleanupModal";
import { DownloadsList } from "../components/downloads/DownloadsList";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { AlertBanner, EmptyState } from "../components/ui/Feedback";
import { useDownloads } from "../hooks/useDownloads";
import { formatBytes } from "../lib/format";
import { tx } from "../lib/messages";

const AGE_KEY = "scancleaner.downloads.minAgeDays";
const DEFAULT_DAYS = 30;
const MIN_DAYS = 1;
const MAX_DAYS = 3650;

function savedDays(): number | null {
  try {
    const n = Number(window.localStorage.getItem(AGE_KEY));
    return Number.isInteger(n) && n >= MIN_DAYS && n <= MAX_DAYS ? n : null;
  } catch {
    return null;
  }
}

function saveDays(days: number) {
  try {
    window.localStorage.setItem(AGE_KEY, String(days));
  } catch {
    // The age is only a convenience: without storage it starts from the default again.
  }
}

export function DownloadsView() {
  const { t } = useTranslation();
  const downloads = useDownloads();
  const { result, scanning, error, chosen } = downloads;
  const [days, setDays] = useState<string>(() => String(savedDays() ?? DEFAULT_DAYS));
  const items = useMemo(() => result?.items ?? [], [result]);
  const total = useMemo(() => items.reduce((sum, i) => sum + i.size, 0), [items]);
  const parsed = Number(days);
  const valid = Number.isInteger(parsed) && parsed >= MIN_DAYS && parsed <= MAX_DAYS;

  const scan = () => {
    if (!valid) return;
    saveDays(parsed);
    downloads.scan(parsed);
  };

  return (
    <div className="sc-stagger flex flex-col gap-4">
      <div>
        <h1 className="m-0 text-[18px] font-semibold tracking-[-0.02em] text-fg-primary">
          {t("downloads.title")}
        </h1>
        <p className="m-0 mt-1 text-[13px] text-fg-secondary text-pretty max-w-[72ch]">
          {t("downloads.subtitle")}
        </p>
      </div>

      <Card className="flex flex-col gap-3">
        <label className="flex flex-col gap-1 text-[12.5px] text-fg-secondary">
          {t("downloads.minAge", { min: MIN_DAYS, max: MAX_DAYS })}
          <input
            type="number"
            min={MIN_DAYS}
            max={MAX_DAYS}
            step={1}
            className="mono h-8.5 w-32 rounded-[9px] border border-border-default bg-tile px-3 text-[12.5px] text-fg-primary"
            value={days}
            aria-invalid={!valid}
            onChange={(e) => setDays(e.target.value)}
          />
        </label>
        <div className="flex items-center gap-2">
          <Button variant="primary" disabled={scanning || !valid} onClick={scan}>
            <Search size={13} aria-hidden="true" />
            {t(scanning ? "downloads.scanning" : "downloads.scan")}
          </Button>
        </div>
      </Card>
      {error && <AlertBanner tone="danger">{tx(error)}</AlertBanner>}
      {result?.notice && (
        <AlertBanner tone="warning">{t(`downloads.notice.${result.notice}`)}</AlertBanner>
      )}

      {result && !scanning && !result.notice && items.length === 0 && (
        <EmptyState
          icon={<Download size={22} aria-hidden="true" />}
          title={t("downloads.none")}
          description={t("downloads.noneHint", { days: result.minAgeDays })}
        />
      )}

      {result && items.length > 0 && (
        <>
          <div className="text-[12.5px] text-fg-secondary">
            {t("downloads.summary", { count: items.length, size: formatBytes(total) })}{" "}
            {items.length < result.total && t("downloads.truncated", { shown: items.length })}
          </div>
          <DownloadsList items={items} chosen={chosen} onToggle={downloads.toggle} />
          <div className="flex items-center justify-between flex-wrap gap-3">
            <span className="text-[12.5px] text-fg-secondary" aria-live="polite">
              {t("downloads.selected", { count: chosen.size })}
            </span>
            <div className="flex items-center gap-2">
              <Button
                size="sm"
                variant="ghost"
                disabled={chosen.size === 0}
                onClick={() => downloads.setChosen(new Set())}
              >
                {t("common.deselectAll")}
              </Button>
              <Button
                variant="danger"
                disabled={chosen.size === 0 || scanning}
                onClick={() => downloads.preview("recycle_bin")}
              >
                <Trash2 size={13} aria-hidden="true" />
                {t("downloads.delete")}
              </Button>
            </div>
          </div>
        </>
      )}

      {downloads.plan && (
        <CleanupModal
          plan={downloads.plan}
          executing={downloads.executing}
          result={downloads.outcome}
          onChangeMode={downloads.preview}
          onExecute={downloads.execute}
          onClose={downloads.close}
        />
      )}
    </div>
  );
}
