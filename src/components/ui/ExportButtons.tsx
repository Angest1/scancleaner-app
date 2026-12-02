import { Download } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { type ExportFormat, type ExportSource, exportApi } from "../../lib/ipcExport";
import { tx } from "../../lib/messages";
import { Button } from "./Button";

interface ExportButtonsProps {
  /** What to export, as it is when the button is pressed. `null` while there is nothing. */
  source: ExportSource | null;
  disabled?: boolean;
  /** The buttons export the selection, not everything: the text says so. */
  selection?: boolean;
  /** Message to show once the file is written. */
  onMessage: (message: string) => void;
}

/** CSV (opens in Excel) and JSON of the same rows. Exporting never changes the results. */
export function ExportButtons({
  source,
  disabled = false,
  selection = false,
  onMessage,
}: ExportButtonsProps) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);

  const run = (format: ExportFormat) => {
    if (!source) return;
    setBusy(true);
    exportApi
      .exportEntries(source, format)
      .then((path) => path && onMessage(t("export.done", { path })))
      .catch((e) => onMessage(tx(e)))
      .finally(() => setBusy(false));
  };

  const off = disabled || busy || !source;
  return (
    <div className="flex items-center gap-1.5">
      <Button size="sm" disabled={off} onClick={() => run("csv")}>
        <Download size={13} aria-hidden="true" />
        {t(selection ? "export.csvSelection" : "export.csv")}
      </Button>
      <Button size="sm" disabled={off} onClick={() => run("json")}>
        <Download size={13} aria-hidden="true" />
        {t(selection ? "export.jsonSelection" : "export.json")}
      </Button>
    </div>
  );
}
