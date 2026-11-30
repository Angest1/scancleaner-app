import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes } from "../../lib/format";
import { api } from "../../lib/ipc";
import type { CleanProfile, ScheduledPreview } from "../../lib/ipcScheduledTypes";
import { tx } from "../../lib/messages";
import { describeConditions, describeSchedule, formatDateTime } from "../../lib/scheduledFormat";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { AlertBanner } from "../ui/Feedback";
import { Modal } from "../ui/Modal";
import { SkeletonRows } from "../ui/SkeletonBlocks";

interface PreviewModalProps {
  profile: CleanProfile;
  /** When present, the preview is the confirmation to register the task. */
  onConfirm?: () => Promise<void>;
  onEdit?: () => void;
  onClose: () => void;
}

export function PreviewModal({ profile, onConfirm, onEdit, onClose }: PreviewModalProps) {
  const { t } = useTranslation();
  const [preview, setPreview] = useState<ScheduledPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    setPreview(null);
    setError(null);
    api
      .scheduledPreview(profile)
      .then((p) => alive && setPreview(p))
      .catch((e) => alive && setError(String(e)));
    return () => {
      alive = false;
    };
  }, [profile]);

  const confirm = () => {
    if (!onConfirm) return;
    setBusy(true);
    setError(null);
    onConfirm()
      .catch((e) => setError(String(e)))
      .finally(() => setBusy(false));
  };

  return (
    <Modal
      title={
        onConfirm
          ? t("scheduled.preview.activateTitle")
          : t("scheduled.preview.title", { name: tx(profile.nombre) })
      }
      subtitle={`${tx(profile.nombre)} · ${describeSchedule(profile.programacion)}`}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{onConfirm ? t("common.cancel") : t("common.close")}</Button>
          {onEdit && <Button onClick={onEdit}>{t("scheduled.preview.editProfile")}</Button>}
          {onConfirm && (
            <Button variant="primary" disabled={busy || !preview} onClick={confirm}>
              {busy ? t("scheduled.preview.activating") : t("scheduled.preview.activate")}
            </Button>
          )}
        </>
      }
    >
      {error && <AlertBanner tone="danger">{tx(error)}</AlertBanner>}
      <div className="flex flex-wrap gap-1.5">
        {describeConditions(profile).map((c) => (
          <Badge key={c}>{c}</Badge>
        ))}
      </div>
      {!preview ? (
        !error && (
          <>
            <output className="text-[12.5px] text-fg-secondary">
              {t("scheduled.preview.computing")}
            </output>
            <SkeletonRows count={4} />
          </>
        )
      ) : (
        <div className="sc-stagger flex flex-col gap-3.5">
          <dl className="sc-stagger m-0 grid grid-cols-1 sm:grid-cols-3 gap-3">
            <Figure
              label={t("scheduled.preview.wouldFree")}
              value={formatBytes(preview.estimatedBytes)}
            />
            <Figure
              label={t("scheduled.preview.nextRun")}
              value={formatDateTime(preview.nextRun)}
            />
            <Figure
              label={t("scheduled.preview.toReview")}
              value={formatBytes(preview.reviewBytes)}
            />
          </dl>
          <ul className="m-0 p-0 list-none rounded-[10px] border border-border-subtle overflow-hidden">
            {preview.rules.map((r) => (
              <li
                key={r.ruleId}
                className="px-3 py-2 border-b border-border-subtle last:border-b-0 flex items-start justify-between gap-3 text-[12.5px]"
              >
                <div className="min-w-0">
                  <div className={r.skipped ? "text-fg-secondary" : "text-fg-primary"}>
                    {tx(r.nombre)}
                  </div>
                  <div className="text-[11.5px] text-fg-secondary">
                    {tx(r.skipped) || t("scheduled.preview.items", { count: r.items })}
                  </div>
                </div>
                <div className="shrink-0 text-right">
                  {r.skipped ? (
                    <Badge>{t("scheduled.preview.notRun")}</Badge>
                  ) : (
                    <span className="mono text-fg-primary">
                      {r.upperBound
                        ? t("scheduled.preview.upTo", { size: formatBytes(r.bytes) })
                        : formatBytes(r.bytes)}
                    </span>
                  )}
                </div>
              </li>
            ))}
          </ul>
          {preview.rules.some((r) => r.upperBound) && (
            <p className="m-0 text-[11.5px] text-fg-secondary">{t("scheduled.preview.upToHint")}</p>
          )}
        </div>
      )}
    </Modal>
  );
}

function Figure({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-[10px] bg-canvas border border-border-subtle px-3 py-2.5">
      <dt className="text-[11.5px] text-fg-secondary">{label}</dt>
      <dd className="m-0 mt-0.5 text-[15px] font-semibold text-fg-primary tabular">{value}</dd>
    </div>
  );
}
