import { listen } from "@tauri-apps/api/event";
import { ShieldBan, Terminal, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { formatBytes } from "../lib/format";
import type { CleanupProgressEvent, DevCleanupPlan, DevCleanupResult } from "../lib/ipc";
import { modeLabel, statusLabel } from "../lib/labels";
import { tx } from "../lib/messages";
import { ActionProgressStage } from "./ui/ActionMotion";
import { Badge } from "./ui/Badge";
import { Button } from "./ui/Button";
import { AlertBanner } from "./ui/Feedback";
import { Modal } from "./ui/Modal";

interface DevCleanupModalProps {
  plan: DevCleanupPlan;
  executing: boolean;
  result: DevCleanupResult | null;
  useRecycleBin: boolean;
  onToggleRecycleBin: (val: boolean) => void;
  onExecute: () => void;
  onClose: () => void;
}

export function DevCleanupModal({
  plan,
  executing,
  result,
  useRecycleBin,
  onToggleRecycleBin,
  onExecute,
  onClose,
}: DevCleanupModalProps) {
  const { t } = useTranslation();
  const [liveProgress, setLiveProgress] = useState<CleanupProgressEvent | null>(null);

  useEffect(() => {
    if (!executing) {
      setLiveProgress(null);
      return;
    }
    let unsub: (() => void) | null = null;
    let active = true;
    listen<CleanupProgressEvent>("dev-cleanup-progress", (ev) => {
      if (active && ev.payload && ev.payload.planId === plan.planId) {
        setLiveProgress(ev.payload);
      }
    })
      .then((fn) => {
        if (active) unsub = fn;
        else fn();
      })
      .catch(() => {});

    return () => {
      active = false;
      unsub?.();
    };
  }, [executing, plan.planId]);

  const footer = result ? (
    <Button variant="primary" onClick={onClose}>
      {t("common.close")}
    </Button>
  ) : executing ? (
    <div className="text-[12px] text-fg-muted">{t("dev.modal.inProgress")}</div>
  ) : (
    <>
      <Button onClick={onClose}>{t("common.cancel")}</Button>
      <Button variant="danger" disabled={plan.items.length === 0} onClick={onExecute}>
        <Trash2 size={14} />
        {t("dev.modal.confirm")}
      </Button>
    </>
  );

  return (
    <Modal
      title={
        result ? t("dev.modal.result") : executing ? t("dev.modal.running") : t("dev.modal.dryRun")
      }
      onClose={executing ? () => {} : onClose}
      footer={footer}
      maxWidthClass="max-w-[740px]"
    >
      {executing && !result ? (
        <div key="executing" className="animate-stage-swap">
          <ActionProgressStage
            title={t("dev.modal.runningPlan")}
            subtitle={t("dev.modal.runningPlanHint")}
            progress={liveProgress}
            totalItemsFallback={plan.items.length}
            totalBytesFallback={plan.totalEstimatedBytes}
          />
        </div>
      ) : result ? (
        <div key="result" className="animate-stage-swap flex flex-col gap-3.5">
          <AlertBanner tone={result.failedCount > 0 ? "warning" : "success"}>
            <div className="font-semibold text-fg-primary">
              {t("cleanup.modal.realFreed")}{" "}
              <span className="mono">
                {formatBytes(result.realFreedBytes ?? result.totalFreedBytes)}
              </span>{" "}
              <span className="text-[12px] font-normal text-fg-secondary">
                {t("cleanup.modal.estimated", { size: formatBytes(result.totalEstimatedBytes) })}
              </span>
            </div>
            <div className="text-[12px] text-fg-secondary mt-0.5 tabular">
              {t("dev.modal.counts", {
                completed: result.succeededCount,
                skipped: result.skippedCount,
                failed: result.failedCount,
              })}
            </div>
            {result.discrepancyExplanation && (
              <div className="text-[11.5px] text-warning-text mt-1">
                {tx(result.discrepancyExplanation)}
              </div>
            )}
          </AlertBanner>

          <div className="max-h-[300px] overflow-auto flex flex-col gap-1.5">
            {result.outcomes.map((o) => (
              <div
                key={o.id}
                className="px-3 py-2 rounded-[7px] bg-canvas border border-border-subtle flex items-start justify-between gap-3"
              >
                <div className="min-w-0">
                  <div className="font-medium text-[12.5px] text-fg-primary">{tx(o.nombre)}</div>
                  <div className="mono text-[11.5px] text-fg-muted break-all">{o.path}</div>
                  <div className="mono text-[11px] text-fg-secondary mt-0.5">
                    {t("dev.modal.itemResult", {
                      method: modeLabel(o.methodLabel),
                      freed: formatBytes(o.freedBytes),
                    })}
                  </div>
                  {o.detail && (
                    <div className="text-[11.5px] text-warning-text mt-0.5">{tx(o.detail)}</div>
                  )}
                </div>
                <Badge
                  tone={
                    o.status === "failed" || o.status === "blocked"
                      ? "danger"
                      : o.status === "skipped"
                        ? "warning"
                        : "success"
                  }
                >
                  {statusLabel(o.status)}
                </Badge>
              </div>
            ))}
          </div>
        </div>
      ) : (
        <div key="preview" className="animate-stage-swap flex flex-col gap-3.5">
          <div className="px-4 py-3 rounded-[8px] bg-canvas border border-border-default flex items-center justify-between gap-3 flex-wrap">
            <div>
              <div className="text-[11.5px] text-fg-muted">{t("dev.modal.estimate")}</div>
              <div className="mono text-[22px] font-semibold text-accent leading-tight mt-0.5">
                {formatBytes(plan.totalEstimatedBytes)}
              </div>
            </div>
            <div className="text-right text-[12.5px] tabular">
              <div className="text-fg-primary font-medium">
                {t("cleanup.modal.ready", { count: plan.items.length })}
              </div>
              {plan.blockedItems.length > 0 && (
                <div className="text-danger-text text-[12px] mt-0.5">
                  {t("dev.modal.blocked", { count: plan.blockedItems.length })}
                </div>
              )}
            </div>
          </div>

          <label className="flex items-center gap-2 text-[12.5px] text-fg-secondary cursor-pointer select-none">
            <input
              type="checkbox"
              className="accent-accent"
              checked={useRecycleBin}
              onChange={(e) => onToggleRecycleBin(e.target.checked)}
            />
            <span>
              <Trans
                i18nKey="dev.modal.useRecycleBin"
                components={{ code: <code className="mono" /> }}
              />
            </span>
          </label>

          {plan.warnings.map((w) => (
            <AlertBanner key={w} tone="warning">
              {tx(w)}
            </AlertBanner>
          ))}

          {plan.blockedItems.length > 0 && (
            <div className="px-3.5 py-3 rounded-[8px] bg-danger-soft border border-danger-border">
              <div className="flex items-center gap-1.5 font-semibold text-[12.5px] text-fg-primary mb-1.5">
                <ShieldBan size={14} className="text-danger" />
                {t("dev.modal.blacklisted")}
              </div>
              <div className="flex flex-col gap-1">
                {plan.blockedItems.map((b) => (
                  <div key={b.id} className="text-[12px] text-danger-text break-all">
                    <strong>{tx(b.nombre)}</strong> (<span className="mono">{b.path}</span>) —{" "}
                    {tx(b.reason)}
                  </div>
                ))}
              </div>
            </div>
          )}

          <div className="max-h-[280px] overflow-auto flex flex-col gap-1.5">
            {plan.items.map((item) => (
              <div
                key={item.id}
                className="px-3 py-2 rounded-[7px] bg-canvas border border-border-subtle flex items-start justify-between gap-3"
              >
                <div className="min-w-0">
                  <div className="font-medium text-[12.5px] text-fg-primary flex items-center gap-1.5 flex-wrap">
                    <span>{tx(item.nombre)}</span>
                    <Badge tone={item.nivel === "seguro" ? "success" : "warning"}>
                      {item.nivel === "seguro" ? t("common.safe") : t("common.review")}
                    </Badge>
                  </div>
                  <div className="mono text-[11.5px] text-fg-muted break-all">{item.path}</div>
                  <div className="text-[11px] text-fg-secondary mt-0.5 flex items-center gap-1.5 flex-wrap">
                    {item.effectiveMethod === "comando-oficial" && item.command ? (
                      <>
                        <Terminal size={11} className="text-accent shrink-0" />
                        <code className="mono">{item.command.join(" ")}</code>
                      </>
                    ) : item.effectiveMethod === "papelera" ? (
                      <span>{t("dev.modal.recycleBin")}</span>
                    ) : (
                      <span>{t("dev.modal.permanent")}</span>
                    )}
                  </div>
                </div>
                <span className="mono font-medium text-[12px] text-accent shrink-0">
                  {formatBytes(item.estimatedBytes)}
                </span>
              </div>
            ))}
          </div>
        </div>
      )}
    </Modal>
  );
}
