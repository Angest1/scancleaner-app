import { listen } from "@tauri-apps/api/event";
import { ShieldBan, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes } from "../lib/format";
import type { CleanupMode, CleanupPlan, CleanupProgressEvent, CleanupResult } from "../lib/ipc";
import { statusLabel } from "../lib/labels";
import { tx } from "../lib/messages";
import { ActionProgressStage } from "./ui/ActionMotion";
import { Badge } from "./ui/Badge";
import { Button } from "./ui/Button";
import { AlertBanner } from "./ui/Feedback";
import { Modal } from "./ui/Modal";
import { SegmentedControl } from "./ui/SegmentedControl";

interface CleanupModalProps {
  plan: CleanupPlan;
  executing: boolean;
  result: CleanupResult | null;
  onChangeMode: (mode: CleanupMode) => void;
  onExecute: (confirmedPermanent: boolean) => void;
  onClose: () => void;
  /** Asks for the explicit confirmation even out of the permanent mode, with this text. */
  confirmText?: string;
}

export function CleanupModal({
  plan,
  executing,
  result,
  onChangeMode,
  onExecute,
  onClose,
  confirmText,
}: CleanupModalProps) {
  const { t } = useTranslation();
  const [confirmPermanent, setConfirmPermanent] = useState(false);
  const [liveProgress, setLiveProgress] = useState<CleanupProgressEvent | null>(null);
  const needsConfirm = plan.mode === "permanent" || confirmText !== undefined;
  const canExecute = plan.items.length > 0 && !executing && (!needsConfirm || confirmPermanent);

  useEffect(() => {
    if (!executing) {
      setLiveProgress(null);
      return;
    }
    let unsub: (() => void) | null = null;
    let active = true;
    listen<CleanupProgressEvent>("cleanup-progress", (ev) => {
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
    <div className="text-[12px] text-fg-muted">{t("cleanup.modal.processing")}</div>
  ) : (
    <>
      <Button onClick={onClose}>{t("common.cancel")}</Button>
      <Button
        variant={plan.mode === "recycle_bin" ? "primary" : "danger"}
        disabled={!canExecute}
        onClick={() => onExecute(confirmPermanent)}
      >
        <Trash2 size={14} />
        {t("cleanup.modal.confirm")}
      </Button>
    </>
  );

  return (
    <Modal
      title={
        result
          ? t("cleanup.modal.result")
          : executing
            ? t("cleanup.modal.running")
            : t("cleanup.modal.preview")
      }
      onClose={executing ? () => {} : onClose}
      footer={footer}
    >
      {executing && !result ? (
        <div key="executing" className="animate-stage-swap">
          <ActionProgressStage
            title={
              plan.mode === "recycle_bin"
                ? t("cleanup.modal.sendingToBin")
                : plan.mode === "empty_recycle_bin"
                  ? t("cleanup.modal.emptyingBin")
                  : t("cleanup.modal.deleting")
            }
            progress={liveProgress}
            totalItemsFallback={Math.max(1, plan.items.length)}
            totalBytesFallback={plan.totalBytes}
          />
        </div>
      ) : result ? (
        <div key="result" className="animate-stage-swap flex flex-col gap-3.5">
          <AlertBanner tone="success">
            <div className="font-semibold text-fg-primary">
              {t("cleanup.modal.realFreed")}{" "}
              <span className="mono">
                {formatBytes(result.realFreedBytes ?? result.freedBytes)}
              </span>{" "}
              <span className="text-[12px] font-normal text-fg-secondary">
                {t("cleanup.modal.estimated", {
                  size: formatBytes(result.estimatedBytes ?? result.freedBytes),
                })}
              </span>
            </div>
            <div className="text-[12px] text-fg-secondary mt-0.5 tabular">
              {t("cleanup.modal.counts", {
                completed: result.succeededCount,
                failed: result.failedCount,
                blocked: result.skippedCount,
              })}
            </div>
            {result.discrepancyExplanation && (
              <div className="text-[11.5px] text-warning-text mt-1">
                {tx(result.discrepancyExplanation)}
              </div>
            )}
          </AlertBanner>

          <div className="max-h-[280px] overflow-auto flex flex-col gap-1.5">
            {result.outcomes.map((o) => (
              <div
                key={o.path}
                className="px-3 py-2 rounded-[7px] bg-canvas border border-border-subtle flex items-center justify-between gap-3"
              >
                <div className="min-w-0">
                  <div className="mono text-[12px] text-fg-primary break-all">{o.path}</div>
                  {o.detail && (
                    <div className="text-[11.5px] text-danger-text mt-0.5">{tx(o.detail)}</div>
                  )}
                </div>
                <Badge
                  tone={o.status === "failed" || o.status === "blocked" ? "danger" : "success"}
                >
                  {statusLabel(o.status)}
                </Badge>
              </div>
            ))}
          </div>
        </div>
      ) : (
        <div key="preview" className="animate-stage-swap flex flex-col gap-3.5">
          {plan.mode !== "empty_recycle_bin" && (
            <div className="flex items-center justify-between gap-3 flex-wrap">
              <span className="text-[12.5px] text-fg-secondary">{t("cleanup.modal.method")}</span>
              <SegmentedControl
                ariaLabel={t("cleanup.modal.method")}
                value={plan.mode === "permanent" ? "permanent" : "recycle_bin"}
                onChange={(mode) => {
                  if (mode === "recycle_bin") setConfirmPermanent(false);
                  onChangeMode(mode);
                }}
                options={[
                  { value: "recycle_bin", label: t("cleanup.modal.recycleBin") },
                  { value: "permanent", label: t("cleanup.modal.permanent") },
                ]}
              />
            </div>
          )}

          <div className="px-4 py-3 rounded-[8px] bg-canvas border border-border-default flex items-center justify-between gap-3">
            <div>
              <div className="text-[11.5px] text-fg-muted">{t("cleanup.modal.summary")}</div>
              <div className="mono text-[22px] font-semibold text-accent leading-tight mt-0.5">
                {formatBytes(plan.totalBytes)}
              </div>
            </div>
            <div className="text-right text-[12.5px] tabular">
              <div className="text-fg-primary font-medium">
                {t("cleanup.modal.ready", { count: plan.items.length })}
              </div>
              {plan.blockedItems.length > 0 && (
                <div className="text-danger-text text-[12px] mt-0.5">
                  {t("cleanup.modal.blocked", { count: plan.blockedItems.length })}
                </div>
              )}
            </div>
          </div>

          {plan.warnings.map((w) => (
            <AlertBanner key={w} tone="warning">
              {tx(w)}
            </AlertBanner>
          ))}

          {plan.blockedItems.length > 0 && (
            <div className="px-3.5 py-3 rounded-[8px] bg-danger-soft border border-danger-border">
              <div className="flex items-center gap-1.5 font-semibold text-[12.5px] text-fg-primary mb-1.5">
                <ShieldBan size={14} className="text-danger" />
                {t("cleanup.modal.guardrails")}
              </div>
              <div className="flex flex-col gap-1">
                {plan.blockedItems.map((b) => (
                  <div key={b.path} className="text-[12px] text-danger-text break-all">
                    <span className="mono">{b.path}</span> — {tx(b.reason)}
                  </div>
                ))}
              </div>
            </div>
          )}

          <div className="max-h-[240px] overflow-auto flex flex-col gap-1">
            {plan.items.map((item) => (
              <div
                key={item.path}
                className="flex items-center justify-between gap-3 px-2.5 py-1.5 rounded-[6px] bg-canvas border border-border-subtle text-[12px]"
              >
                <span className="mono text-fg-secondary truncate" title={item.path}>
                  {item.path}
                </span>
                <span className="mono text-accent font-medium shrink-0">
                  {formatBytes(item.bytes)}
                </span>
              </div>
            ))}
          </div>

          {needsConfirm && (
            <label className="flex items-start gap-2.5 px-3 py-2.5 rounded-[8px] bg-danger-soft border border-danger-border text-[12.5px] text-danger-text cursor-pointer">
              <input
                type="checkbox"
                className="mt-0.5 accent-danger"
                checked={confirmPermanent}
                onChange={(e) => setConfirmPermanent(e.target.checked)}
              />
              <span>
                {plan.mode === "permanent" ? t("cleanup.modal.confirmPermanent") : confirmText}
              </span>
            </label>
          )}
        </div>
      )}
    </Modal>
  );
}
