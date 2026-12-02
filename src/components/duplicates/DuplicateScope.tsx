import { FolderPlus, Search, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { type DriveInfo, api } from "../../lib/ipc";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { CheckRow, FieldGroup, NumberField } from "../ui/FormFields";

const MB = 1024 * 1024;

interface DuplicateScopeProps {
  drives: DriveInfo[];
  scanning: boolean;
  onScan: (roots: string[], minBytes: number) => void;
  onCancel: () => void;
  onError: (message: string) => void;
}

export function DuplicateScope({
  drives,
  scanning,
  onScan,
  onCancel,
  onError,
}: DuplicateScopeProps) {
  const { t } = useTranslation();
  const [checked, setChecked] = useState<Set<string>>(new Set());
  const [folders, setFolders] = useState<string[]>([]);
  const [minMb, setMinMb] = useState<number | null>(1);
  const available = drives.filter((d) => d.available);
  const roots = [
    ...available.filter((d) => checked.has(d.rootPath)).map((d) => d.rootPath),
    ...folders,
  ];

  const toggleDrive = (root: string, on: boolean) =>
    setChecked((prev) => {
      const next = new Set(prev);
      if (on) next.add(root);
      else next.delete(root);
      return next;
    });

  const addFolder = () =>
    api
      .devPickProjectRoot()
      .then((dir) => {
        if (dir) setFolders((prev) => (prev.includes(dir) ? prev : [...prev, dir]));
      })
      .catch((e) => onError(String(e)));

  return (
    <Card className="flex flex-col gap-4">
      <FieldGroup title={t("duplicates.scope")}>
        <div className="flex flex-wrap gap-x-5 gap-y-2">
          {available.map((d) => (
            <CheckRow
              key={d.rootPath}
              label={d.label ? `${d.rootPath} ${d.label}` : d.rootPath}
              checked={checked.has(d.rootPath)}
              disabled={scanning}
              onChange={(on) => toggleDrive(d.rootPath, on)}
            />
          ))}
        </div>
        {folders.map((f) => (
          <div key={f} className="flex items-center gap-2 text-[12.5px] text-fg-primary min-w-0">
            <span className="mono truncate" title={f}>
              {f}
            </span>
            <Button
              variant="ghost"
              size="icon"
              disabled={scanning}
              aria-label={t("duplicates.removeFolder", { path: f })}
              onClick={() => setFolders((prev) => prev.filter((x) => x !== f))}
            >
              <X size={13} aria-hidden="true" />
            </Button>
          </div>
        ))}
      </FieldGroup>
      <div className="flex items-center justify-between flex-wrap gap-3">
        <div className="flex items-center flex-wrap gap-3">
          <Button size="sm" disabled={scanning} onClick={addFolder}>
            <FolderPlus size={13} aria-hidden="true" />
            {t("duplicates.addFolder")}
          </Button>
          <NumberField
            label={t("duplicates.minSize")}
            unit="MB"
            min={1}
            max={1_000_000}
            value={minMb}
            disabled={scanning}
            onChange={setMinMb}
          />
        </div>
        {scanning ? (
          <Button onClick={onCancel}>{t("duplicates.stop")}</Button>
        ) : (
          <Button
            variant="primary"
            disabled={roots.length === 0}
            onClick={() => onScan(roots, Math.max(1, minMb ?? 1) * MB)}
          >
            <Search size={13} aria-hidden="true" />
            {t("duplicates.scan")}
          </Button>
        )}
      </div>
    </Card>
  );
}
