import { Link2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes } from "../../lib/format";
import type { CleanupResult } from "../../lib/ipc";
import type { HardlinkPlan } from "../../lib/ipcDuplicates";
import { tx } from "../../lib/messages";
import { Button } from "../ui/Button";
import { AlertBanner } from "../ui/Feedback";
import { CheckRow } from "../ui/FormFields";
import { Modal } from "../ui/Modal";

interface HardlinkModalProps {
  plan: HardlinkPlan;
  executing: boolean;
  result: CleanupResult | null;
  onExecute: () => void;
  onClose: () => void;
}

export function HardlinkModal({ plan, executing, result, onExecute, onClose }: HardlinkModalProps) {
  const { t } = useTranslation();
  const [confirmed, setConfirmed] = useState(false);
  const refused = result
    ? result.outcomes
        .filter((o) => o.status === "blocked")
        .map((o) => ({ path: o.path, reason: o.detail ?? "" }))
    : plan.blockedItems;

  return (
    <Modal
      title={t("duplicates.hardlink.title")}
      onClose={executing ? () => {} : onClose}
      footer={
        result ? (
          <Button variant="primary" onClick={onClose}>
            {t("common.close")}
          </Button>
        ) : (
          <>
            <Button disabled={executing} onClick={onClose}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="warning"
              disabled={!confirmed || executing || plan.items.length === 0}
              onClick={onExecute}
            >
              <Link2 size={14} aria-hidden="true" />
              {executing ? t("duplicates.hardlink.running") : t("duplicates.hardlink.confirm")}
            </Button>
          </>
        )
      }
    >
      <div className="flex flex-col gap-3.5 text-[12.5px] text-fg-secondary">
        {result ? (
          <AlertBanner tone={result.failedCount > 0 ? "warning" : "success"}>
            {t("duplicates.hardlink.done", {
              count: result.succeededCount,
              size: formatBytes(result.freedBytes),
            })}
          </AlertBanner>
        ) : (
          <>
            <AlertBanner tone="warning">{t("duplicates.hardlink.warning")}</AlertBanner>
            <p className="m-0">
              {t("duplicates.hardlink.summary", {
                count: plan.items.length,
                size: formatBytes(plan.totalBytes),
              })}
            </p>
            <PathList items={plan.items.map((i) => ({ path: i.path, reason: "" }))} />
            <CheckRow
              label={t("duplicates.hardlink.understood")}
              checked={confirmed}
              disabled={executing}
              onChange={setConfirmed}
            />
          </>
        )}
        {refused.length > 0 && (
          <div className="flex flex-col gap-1.5">
            <strong className="text-fg-primary">
              {t("duplicates.hardlink.refused", { count: refused.length })}
            </strong>
            <PathList items={refused} />
          </div>
        )}
      </div>
    </Modal>
  );
}

function PathList({ items }: { items: { path: string; reason: string }[] }) {
  return (
    <ul className="m-0 p-0 list-none max-h-[180px] overflow-auto flex flex-col gap-1">
      {items.slice(0, 500).map((i) => (
        <li key={i.path} className="min-w-0">
          <span className="mono break-all text-fg-primary">{i.path}</span>
          {i.reason && <span className="block text-[11.5px]">{tx(i.reason)}</span>}
        </li>
      ))}
    </ul>
  );
}
