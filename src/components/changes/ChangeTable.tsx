import { useTranslation } from "react-i18next";
import { formatBytes, formatPercent, formatSignedBytes } from "../../lib/format";
import type { HistoryDelta } from "../../lib/ipcHistory";
import { Badge } from "../ui/Badge";

interface ChangeTableProps {
  title: string;
  empty: string;
  rows: HistoryDelta[];
  onOpen: (path: string) => void;
}

/** Folders with their change. The sign and the arrow say what the colour says. */
export function ChangeTable({ title, empty, rows, onOpen }: ChangeTableProps) {
  const { t } = useTranslation();
  return (
    <div className="flex flex-col gap-2">
      <h3 className="m-0 text-[13px] font-semibold text-fg-primary">{title}</h3>
      {rows.length === 0 ? (
        <p className="m-0 text-[12.5px] text-fg-muted">{empty}</p>
      ) : (
        <table className="w-full text-[12.5px] border-collapse">
          <thead>
            <tr className="text-left text-fg-muted">
              <th className="font-medium py-1 pr-2">{t("changes.col.folder")}</th>
              <th className="font-medium py-1 px-2 text-right">{t("changes.col.before")}</th>
              <th className="font-medium py-1 px-2 text-right">{t("changes.col.now")}</th>
              <th className="font-medium py-1 pl-2 text-right">{t("changes.col.change")}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => {
              const up = r.deltaBytes > 0;
              return (
                <tr key={r.path} className="border-t border-border-subtle">
                  <td className="py-1.5 pr-2 max-w-0 w-full">
                    <button
                      type="button"
                      title={t("changes.open", { path: r.path })}
                      onClick={() => onOpen(r.path)}
                      className="block max-w-full truncate bg-transparent border-0 p-0 text-left mono text-[12px] text-accent cursor-pointer hover:underline"
                    >
                      {r.path}
                    </button>
                    {r.status !== "changed" && (
                      <Badge
                        tone="neutral"
                        className="ml-2"
                        title={r.status === "added" ? t("changes.newHint") : t("changes.goneHint")}
                      >
                        {r.status === "added" ? t("changes.new") : t("changes.gone")}
                      </Badge>
                    )}
                  </td>
                  <td className="py-1.5 px-2 text-right mono whitespace-nowrap text-fg-secondary">
                    {r.status === "added" ? "—" : formatBytes(r.oldBytes)}
                  </td>
                  <td className="py-1.5 px-2 text-right mono whitespace-nowrap text-fg-secondary">
                    {r.status === "removed" ? "—" : formatBytes(r.newBytes)}
                  </td>
                  <td
                    className={`py-1.5 pl-2 text-right mono whitespace-nowrap font-semibold ${up ? "text-danger-text" : "text-success-text"}`}
                  >
                    {up ? "▲ " : "▼ "}
                    {formatSignedBytes(r.deltaBytes)}
                    {r.percent !== null && (
                      <span className="font-normal text-fg-muted">
                        {" "}
                        ({r.percent > 0 ? "+" : "-"}
                        {formatPercent(Math.abs(r.percent))})
                      </span>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
    </div>
  );
}
