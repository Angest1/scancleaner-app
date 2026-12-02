import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { DevCleanupModal } from "../components/DevCleanupModal";
import { Badge } from "../components/ui/Badge";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { AlertBanner } from "../components/ui/Feedback";
import { formatBytes } from "../lib/format";
import { communityApi } from "../lib/ipcCommunity";
import type { CommunityReport } from "../lib/ipcCommunityTypes";
import type { DevCleanupPlan, DevCleanupResult } from "../lib/ipcDevTypes";
import { tx } from "../lib/messages";

/** Community cleaners per app: always for review, Recycle Bin, nothing preselected. */
export function CommunityCleanersView({ onToast }: { onToast: (message: string) => void }) {
  const { t } = useTranslation();
  const [report, setReport] = useState<CommunityReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [plan, setPlan] = useState<DevCleanupPlan | null>(null);
  const [result, setResult] = useState<DevCleanupResult | null>(null);
  const [executing, setExecuting] = useState(false);

  const load = useCallback(
    () =>
      communityApi
        .scan()
        .then((r) => {
          setReport(r);
          setError(null);
          setSelected(new Set());
        })
        .catch((e) => setError(String(e))),
    [],
  );
  useEffect(() => {
    void load();
  }, [load]);

  const toggle = (id: string) =>
    setSelected((prev) => {
      const next = new Set(prev);
      if (!next.delete(id)) next.add(id);
      return next;
    });

  const importFile = () =>
    communityApi
      .importWinapp2()
      .then((s) => {
        if (s) onToast(t("community.imported", { imported: s.imported, discarded: s.discarded }));
        return load();
      })
      .catch((e) => setError(String(e)));

  const clearImport = () =>
    communityApi
      .clearImport()
      .then(load)
      .catch((e) => setError(String(e)));

  const preview = () =>
    communityApi
      .preview([...selected])
      .then(setPlan)
      .catch((e) => setError(String(e)));

  const execute = () => {
    if (!plan) return;
    setExecuting(true);
    communityApi
      .execute(plan.planId)
      .then((r) => {
        setResult(r);
        onToast(t("community.done", { count: r.succeededCount }));
      })
      .catch((e) => setError(String(e)))
      .finally(() => setExecuting(false));
  };

  return (
    <div className="sc-stagger flex flex-col gap-4 pb-6">
      <div className="flex items-start justify-between flex-wrap gap-3">
        <div>
          <h1 className="m-0 text-[18px] font-semibold tracking-[-0.02em] text-fg-primary">
            {t("community.title")}
          </h1>
          <p className="m-0 mt-1 text-[13px] text-fg-secondary text-pretty max-w-[72ch]">
            {t("community.subtitle")}
          </p>
        </div>
        <div className="flex gap-2 flex-wrap">
          <Button onClick={() => void load()}>{t("community.scan")}</Button>
          <Button onClick={() => void importFile()} title={t("community.importHint")}>
            {t("community.importWinapp2")}
          </Button>
          {report && report.imported + report.discarded > 0 && (
            <Button variant="ghost" onClick={() => void clearImport()}>
              {t("community.clearImport")}
            </Button>
          )}
          <Button variant="primary" disabled={selected.size === 0} onClick={() => void preview()}>
            {t("community.clean")}
          </Button>
        </div>
      </div>

      {error && <AlertBanner tone="danger">{tx(error)}</AlertBanner>}
      {report?.warnings.map((w) => (
        <AlertBanner key={w} tone="warning">
          {tx(w)}
        </AlertBanner>
      ))}
      {report && report.imported + report.discarded > 0 && (
        <p className="m-0 text-[12.5px] text-fg-secondary">
          {t("community.imported", { imported: report.imported, discarded: report.discarded })}
        </p>
      )}
      {report && report.candidates.length === 0 && (
        <p className="m-0 text-[13px] text-fg-secondary">{t("community.empty")}</p>
      )}

      <ul className="m-0 p-0 list-none flex flex-col gap-2.5">
        {report?.candidates.map((c) => {
          const busy = c.blockingProcessesRunning.length > 0;
          return (
            <li key={c.id}>
              <Card className="flex gap-3 items-start p-3">
                <input
                  type="checkbox"
                  className="mt-1"
                  checked={selected.has(c.id)}
                  onChange={() => toggle(c.id)}
                  aria-label={tx(c.nombre)}
                />
                <div className="flex flex-col gap-1 min-w-0">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-[13.5px] font-medium text-fg-primary">
                      {tx(c.nombre)}
                    </span>
                    <Badge tone="warning">{c.nivel}</Badge>
                    <Badge>{tx(c.origen)}</Badge>
                    <span className="text-[12px] text-fg-secondary">
                      {formatBytes(c.sizeBytes)}
                    </span>
                  </div>
                  <code className="text-[11.5px] text-fg-secondary break-all">{c.path}</code>
                  <p className="m-0 text-[12.5px] text-fg-secondary text-pretty">
                    <strong>{t("community.loses")}: </strong>
                    {tx(c.comoRegenerar)}
                  </p>
                  {busy && (
                    <p className="m-0 text-[12.5px] text-warning-text">
                      {t("community.running", { processes: c.blockingProcessesRunning.join(", ") })}
                    </p>
                  )}
                </div>
              </Card>
            </li>
          );
        })}
      </ul>
      {report && report.waiting > 0 && (
        <p className="m-0 text-[12px] text-fg-secondary">
          {t("community.waiting", { count: report.waiting })}
        </p>
      )}

      {plan && (
        <DevCleanupModal
          plan={plan}
          executing={executing}
          result={result}
          useRecycleBin={true}
          onToggleRecycleBin={() => {}}
          onExecute={execute}
          onClose={() => {
            const done = result !== null;
            setPlan(null);
            setResult(null);
            if (done) void load();
          }}
        />
      )}
    </div>
  );
}
