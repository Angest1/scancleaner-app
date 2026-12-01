import { TrendingUp } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { ChangeTable } from "../components/changes/ChangeTable";
import { UsageChart } from "../components/changes/UsageChart";
import { Card } from "../components/ui/Card";
import { AlertBanner, EmptyState } from "../components/ui/Feedback";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { type SinceChoice, useChanges } from "../hooks/useChanges";
import { formatBytes, formatSignedBytes } from "../lib/format";
import type { DriveInfo } from "../lib/ipc";
import { formatSnapshotDate, requestExplorerFolder } from "../lib/ipcHistory";

export function ChangesView({ drives }: { drives: DriveInfo[] }) {
  const { t, i18n } = useTranslation();
  const fixed = useMemo(() => drives.filter((d) => d.available), [drives]);
  const [picked, setPicked] = useState<string | null>(null);
  const [choice, setChoice] = useState<SinceChoice>("yesterday");
  const [date, setDate] = useState("");
  const drive = picked ?? fixed[0]?.rootPath ?? null;
  const { points, changes, failed } = useChanges(drive, choice, date);
  const when = (s: number) => formatSnapshotDate(s, i18n.language);
  const ready = changes?.available === true;

  const controls = (
    <Card className="flex items-end gap-4 flex-wrap">
      <label className="flex flex-col gap-1 text-[12px] text-fg-muted">
        {t("changes.drive")}
        <select
          value={drive ?? ""}
          onChange={(e) => setPicked(e.target.value)}
          className="h-8 rounded-[8px] border border-border-default bg-elevated px-2 text-[13px] text-fg-primary"
        >
          {fixed.map((d) => (
            <option key={d.rootPath} value={d.rootPath}>
              {d.rootPath}
            </option>
          ))}
        </select>
      </label>
      <div className="flex flex-col gap-1 text-[12px] text-fg-muted">
        {t("changes.compareWith")}
        <SegmentedControl
          ariaLabel={t("changes.compareWith")}
          value={choice}
          onChange={setChoice}
          options={[
            { value: "yesterday", label: t("changes.since.yesterday") },
            { value: "days7", label: t("changes.since.days7") },
            { value: "days30", label: t("changes.since.days30") },
            { value: "date", label: t("changes.dateOption") },
          ]}
        />
      </div>
      {choice === "date" && (
        <label className="flex flex-col gap-1 text-[12px] text-fg-muted">
          {t("changes.date")}
          <input
            type="date"
            value={date}
            onChange={(e) => setDate(e.target.value)}
            className="h-8 rounded-[8px] border border-border-default bg-elevated px-2 text-[13px] text-fg-primary"
          />
        </label>
      )}
    </Card>
  );

  return (
    <div className="sc-stagger flex flex-col gap-4">
      <header>
        <h1 className="m-0 text-[18px] font-semibold text-fg-primary">{t("changes.title")}</h1>
        <p className="m-0 mt-1 text-[13px] text-fg-secondary">{t("changes.subtitle")}</p>
      </header>
      {controls}
      {failed && <AlertBanner tone="danger">{t("changes.loadError")}</AlertBanner>}
      {changes && !ready && !failed && (
        <EmptyState
          icon={<TrendingUp size={20} />}
          title={t("changes.empty.title")}
          description={t("changes.empty.description")}
        />
      )}
      {ready && changes && drive && (
        <>
          <Card className="flex flex-col gap-3">
            <div className="flex items-center gap-x-6 gap-y-1 flex-wrap text-[13px]">
              <span className="text-fg-secondary">
                {t("changes.range", {
                  from: when(changes.baselineAt),
                  to: when(changes.currentAt),
                })}
              </span>
              <span className="mono font-semibold text-fg-primary">
                {t("changes.usedDelta")}: {formatSignedBytes(changes.usedDeltaBytes)}
              </span>
            </div>
            {changes.approximate && (
              <AlertBanner tone="info">
                {t("changes.approximate", { date: when(changes.baselineAt) })}
              </AlertBanner>
            )}
            <div className="grid gap-6 lg:grid-cols-2">
              <ChangeTable
                title={t("changes.grew")}
                empty={t("changes.noneGrew")}
                rows={changes.grown}
                onOpen={(path) => requestExplorerFolder(drive, path)}
              />
              <ChangeTable
                title={t("changes.shrank")}
                empty={t("changes.noneShrank")}
                rows={changes.shrunk}
                onOpen={(path) => requestExplorerFolder(drive, path)}
              />
            </div>
          </Card>
          <Card className="flex flex-col gap-2">
            <h3 className="m-0 text-[13px] font-semibold text-fg-primary">
              {t("changes.categories")}
            </h3>
            <ul className="m-0 p-0 list-none grid gap-x-6 gap-y-1 sm:grid-cols-2 text-[12.5px]">
              {changes.categories
                .filter((c) => c.oldBytes !== c.newBytes)
                .map((c) => (
                  <li key={c.key} className="flex justify-between gap-3">
                    <span className="text-fg-secondary">{t(`categories.type.${c.key}`)}</span>
                    <span className="mono text-fg-primary">
                      {formatBytes(c.newBytes)} ({formatSignedBytes(c.newBytes - c.oldBytes)})
                    </span>
                  </li>
                ))}
            </ul>
          </Card>
        </>
      )}
      {drive && points.length >= 2 && (
        <Card>
          <UsageChart points={points} drive={drive} />
        </Card>
      )}
    </div>
  );
}
