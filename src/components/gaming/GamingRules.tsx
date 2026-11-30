import { useState } from "react";
import { formatBytes } from "../../lib/format";
import { type DevCandidate, type DevCleanupPlan, api } from "../../lib/ipc";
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
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [plan, setPlan] = useState<DevCleanupPlan | null>(null);
  const [executing, setExecuting] = useState(false);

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
          `Limpieza gaming: ${r.succeededCount} completados, ${r.skippedCount} omitidos, ${r.failedCount} con error.`,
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
    <section className="flex flex-col gap-2.5">
      <h2 className="m-0 text-[15px] font-semibold text-fg-primary">Cachés que puedes borrar</h2>
      <AlertBanner tone="warning">{shaderNotice}</AlertBanner>
      <div className="flex flex-col gap-1.5">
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
        noun="elementos"
        actionLabel="Revisar antes de borrar"
        onClear={() => setSelected(new Set())}
        onAction={() => void preview()}
      />
      {plan && (
        <Modal
          title="Revisar limpieza gaming"
          maxWidthClass="max-w-[620px]"
          onClose={() => setPlan(null)}
          footer={
            <>
              <Button disabled={executing} onClick={() => setPlan(null)}>
                Cancelar
              </Button>
              <Button
                variant="danger"
                disabled={executing || plan.items.length === 0}
                onClick={() => execute(plan.planId)}
              >
                {executing ? "Limpiando…" : "Enviar a la Papelera"}
              </Button>
            </>
          }
        >
          {plan.warnings.map((w) => (
            <AlertBanner key={w} tone="warning">
              {w}
            </AlertBanner>
          ))}
          {plan.blockedItems.map((b) => (
            <AlertBanner key={b.id} tone="danger">
              {b.nombre}: {b.reason}
            </AlertBanner>
          ))}
          <ul className="m-0 p-0 list-none flex flex-col gap-1.5">
            {plan.items.map((i) => (
              <li key={i.id} className="px-3 py-2 rounded-[8px] bg-canvas text-[12.5px]">
                <span className="flex justify-between gap-3 font-medium text-fg-primary">
                  {i.nombre}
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
