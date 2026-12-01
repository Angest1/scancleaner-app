import { CopyCheck, Download, Link2, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { CleanupModal } from "../components/CleanupModal";
import { DuplicateGroups } from "../components/duplicates/DuplicateGroups";
import { DuplicateScope } from "../components/duplicates/DuplicateScope";
import { HardlinkModal } from "../components/duplicates/HardlinkModal";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { ExportButtons } from "../components/ui/ExportButtons";
import { AlertBanner, EmptyState } from "../components/ui/Feedback";
import { ScanProgressBar } from "../components/ui/ScanProgressBar";
import { useDuplicateActions } from "../hooks/useDuplicateActions";
import { useDuplicates } from "../hooks/useDuplicates";
import {
  type Chosen,
  type KeepRule,
  keepInFolder,
  keepOne,
  toSelection,
  toggle,
  totals,
} from "../lib/duplicateSelect";
import { formatBytes } from "../lib/format";
import { type DriveInfo, type ScanProgress, api } from "../lib/ipc";
import { duplicatesApi } from "../lib/ipcDuplicates";
import { tx } from "../lib/messages";

const RULES: KeepRule[] = ["newest", "oldest", "shortest"];

interface DuplicatesViewProps {
  drives: DriveInfo[];
  onToast: (message: string) => void;
}

export function DuplicatesView({ drives, onToast }: DuplicatesViewProps) {
  const { t } = useTranslation();
  const duplicates = useDuplicates();
  const { scanning, progress, result, error, setError } = duplicates;
  const [chosen, setChosen] = useState<Chosen>(new Map());
  const groups = useMemo(() => result?.groups ?? [], [result]);
  const selected = totals(groups, chosen);
  const actions = useDuplicateActions(
    result?.scanId ?? null,
    toSelection(groups, chosen),
    () => {
      setChosen(new Map());
      duplicates.refresh();
    },
    setError,
  );

  // A new scan numbers its groups again.
  const scanId = result?.scanId;
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when the scan changes
  useEffect(() => setChosen(new Map()), [scanId]);

  const chooseFolder = () =>
    api
      .devPickProjectRoot()
      .then((dir) => {
        if (dir) setChosen(keepInFolder(groups, dir));
      })
      .catch((e) => setError(String(e)));

  const exportGroups = () => {
    if (!result) return;
    duplicatesApi
      .exportCsv(result.scanId)
      .then((path) => {
        if (path) onToast(t("duplicates.exported", { path }));
      })
      .catch((e) => setError(String(e)));
  };

  return (
    <div className="sc-stagger flex flex-col gap-4">
      <div>
        <h1 className="m-0 text-[18px] font-semibold tracking-[-0.02em] text-fg-primary">
          {t("duplicates.title")}
        </h1>
        <p className="m-0 mt-1 text-[13px] text-fg-secondary text-pretty max-w-[72ch]">
          {t("duplicates.subtitle")}
        </p>
      </div>

      <DuplicateScope
        drives={drives}
        scanning={scanning}
        onScan={duplicates.scan}
        onCancel={duplicates.cancel}
        onError={setError}
      />
      {error && <AlertBanner tone="danger">{tx(error)}</AlertBanner>}

      {scanning && (
        <Card className="sc-appear flex flex-col gap-2">
          <div className="text-[12.5px] text-fg-primary">
            {t(progress ? `duplicates.stage.${progress.stage}` : "duplicates.stage.index")}
          </div>
          <ScanProgressBar
            progress={
              progress
                ? ({ progressRatio: progress.done / Math.max(1, progress.total) } as ScanProgress)
                : null
            }
          />
          <div className="mono text-[11.5px] text-fg-secondary truncate">{progress?.current}</div>
        </Card>
      )}

      {result && !scanning && groups.length === 0 && (
        <EmptyState
          icon={<CopyCheck size={22} aria-hidden="true" />}
          title={t("duplicates.none")}
          description={t("duplicates.noneHint")}
        />
      )}

      {result && groups.length > 0 && (
        <>
          <div className="flex items-center justify-between flex-wrap gap-3">
            <div className="text-[12.5px] text-fg-secondary">
              {t("duplicates.summary", {
                count: result.totalGroups,
                size: formatBytes(result.totalWasted),
              })}{" "}
              {groups.length < result.totalGroups &&
                t("duplicates.truncated", { shown: groups.length })}{" "}
              {result.unreadable > 0 && t("duplicates.unreadable", { count: result.unreadable })}
            </div>
            <div className="flex items-center gap-2 flex-wrap">
              <Button size="sm" onClick={exportGroups}>
                <Download size={13} aria-hidden="true" />
                {t("duplicates.export")}
              </Button>
              <ExportButtons
                source={{ kind: "duplicates", scanId: result.scanId, selection: null }}
                onMessage={onToast}
              />
              <ExportButtons
                selection
                disabled={selected.count === 0}
                source={{
                  kind: "duplicates",
                  scanId: result.scanId,
                  selection: toSelection(groups, chosen),
                }}
                onMessage={onToast}
              />
            </div>
          </div>

          <fieldset className="m-0 p-0 border-0 flex items-center flex-wrap gap-2">
            <legend className="sr-only">{t("duplicates.keep.title")}</legend>
            <span aria-hidden="true" className="text-[12.5px] text-fg-secondary">
              {t("duplicates.keep.title")}
            </span>
            {RULES.map((rule) => (
              <Button key={rule} size="sm" onClick={() => setChosen(keepOne(groups, rule))}>
                {t(`duplicates.keep.${rule}`)}
              </Button>
            ))}
            <Button size="sm" onClick={chooseFolder}>
              {t("duplicates.keep.folder")}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              disabled={selected.count === 0}
              onClick={() => setChosen(new Map())}
            >
              {t("common.deselectAll")}
            </Button>
          </fieldset>

          <DuplicateGroups
            groups={groups}
            chosen={chosen}
            onToggle={(group, path) => setChosen((prev) => toggle(group, prev, path))}
          />

          <div className="flex items-center justify-between flex-wrap gap-3">
            <span className="text-[12.5px] text-fg-secondary" aria-live="polite">
              {t("duplicates.selected", {
                count: selected.count,
                size: formatBytes(selected.bytes),
              })}
            </span>
            <div className="flex items-center flex-wrap gap-2">
              <Button
                disabled={selected.count === 0 || scanning}
                title={t("duplicates.hardlink.hint")}
                onClick={actions.previewLinks}
              >
                <Link2 size={13} aria-hidden="true" />
                {t("duplicates.hardlink.action")}
              </Button>
              <Button
                variant="danger"
                disabled={selected.count === 0 || scanning}
                onClick={() => actions.preview("recycle_bin")}
              >
                <Trash2 size={13} aria-hidden="true" />
                {t("duplicates.delete")}
              </Button>
            </div>
          </div>
        </>
      )}

      {actions.plan && (
        <CleanupModal
          plan={actions.plan}
          executing={actions.executing}
          result={actions.result}
          onChangeMode={actions.preview}
          onExecute={actions.execute}
          onClose={actions.close}
        />
      )}
      {actions.linkPlan && (
        <HardlinkModal
          plan={actions.linkPlan}
          executing={actions.executing}
          result={actions.result}
          onExecute={actions.executeLinks}
          onClose={actions.close}
        />
      )}
    </div>
  );
}
