import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useEntrance } from "../../hooks/useEntrance";
import { formatBytes } from "../../lib/format";
import { type DevCandidate, type DevCleanupPlan, api } from "../../lib/ipc";
import { tx } from "../../lib/messages";
import { DevCandidateRow } from "../dev-cleaner/DevCandidateRow";
import { Button } from "../ui/Button";
import { AlertBanner } from "../ui/Feedback";
import { Modal } from "../ui/Modal";
import { SelectionActionBar } from "../ui/SelectionActionBar";

interface GamingRulesProps {
  candidates: DevCandidate[];
  shaderNotice: string;
  onToast: (message: string) => void;
  onError: (message: string) => void;
  onDone: () => void;
}

/** Candidates of the enabled rules. Nothing starts selected. */
export function GamingRules({
  candidates,
  shaderNotice,
  onToast,
  onError,
  onDone,
}: GamingRulesProps) {
  const { t } = useTranslation();
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [plan, setPlan] = useState<DevCleanupPlan | null>(null);
  const [executing, setExecuting] = useState(false);
  const rowsIn = useEntrance(candidates.length > 0);

  if (candidates.length === 0) return null;
  const chosen = candidates.filter((c) => selected.has(c.id));

  const toggle = (c: DevCandidate) =>
    setSelected((prev) => {
      const next = new Set(prev);
      if (!next.delete(c.id)) next.add(c.id);
      return next;
    });

  const preview = () =>
    api
      .gamingPreview(chosen.map((c) => c.id))
      .then(setPlan)
      .catch((e) => onError(String(e)));

  const execute = (planId: string) => {
    setExecuting(true);
    api
      .gamingExecute(planId)
      .then((r) => {
        onToast(
          t("gaming.rules.result", {
            completed: r.succeededCount,
            skipped: r.skippedCount,
            failed: r.failedCount,
          }),
        );
        setSelected(new Set());
        onDone();
      })
      .catch((e) => onError(String(e)))
      .finally(() => {
        setExecuting(false);
        setPlan(null);
      });
  };

  return (
    <section className="sc-stagger flex flex-col gap-2.5">
      <h2 className="m-0 text-[15px] font-semibold text-fg-primary">{t("gaming.rules.title")}</h2>
      <AlertBanner tone="warning">{tx(shaderNotice)}</AlertBanner>
      <div className={`${rowsIn} flex flex-col gap-1.5`}>
        {candidates.map((c) => (
          <DevCandidateRow
            key={c.id}
            item={c}
            checked={selected.has(c.id)}
            locked={c.blockedReason !== null || c.requiresAdmin}
            isElevated={false}
            onToggle={toggle}
            onRelaunchAdmin={() => {}}
          />
        ))}
      </div>
      <SelectionActionBar
        count={chosen.length}
        bytes={chosen.reduce((sum, c) => sum + c.sizeBytes, 0)}
        actionLabel={t("gaming.rules.review")}
        onClear={() => setSelected(new Set())}
        onAction={() => void preview()}
      />
      {plan && (
        <Modal
          title={t("gaming.rules.modalTitle")}
          maxWidthClass="max-w-[620px]"
          onClose={() => setPlan(null)}
          footer={
            <>
              <Button disabled={executing} onClick={() => setPlan(null)}>
                {t("common.cancel")}
              </Button>
              <Button
                variant="danger"
                disabled={executing || plan.items.length === 0}
                onClick={() => execute(plan.planId)}
              >
                {executing ? t("gaming.rules.cleaning") : t("gaming.rules.sendToBin")}
              </Button>
            </>
          }
        >
          {plan.warnings.map((w) => (
            <AlertBanner key={w} tone="warning">
              {tx(w)}
            </AlertBanner>
          ))}
          {plan.blockedItems.map((b) => (
            <AlertBanner key={b.id} tone="danger">
              {tx(b.nombre)}: {tx(b.reason)}
            </AlertBanner>
          ))}
          <ul className="m-0 p-0 list-none flex flex-col gap-1.5">
            {plan.items.map((i) => (
              <li key={i.id} className="px-3 py-2 rounded-[8px] bg-canvas text-[12.5px]">
                <span className="flex justify-between gap-3 font-medium text-fg-primary">
                  {tx(i.nombre)}
                  <span className="mono">{formatBytes(i.estimatedBytes)}</span>
                </span>
                <span className="mono text-[11.5px] text-fg-secondary break-all">{i.path}</span>
              </li>
            ))}
          </ul>
        </Modal>
      )}
    </section>
  );
}
