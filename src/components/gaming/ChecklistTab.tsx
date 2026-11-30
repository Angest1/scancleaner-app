import { Download, RotateCcw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useOnWindowFocus } from "../../hooks/useOnWindowFocus";
import { api } from "../../lib/ipc";
import type { GamingChecklist } from "../../lib/ipcGamingTypes";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { AlertBanner, Skeleton } from "../ui/Feedback";
import { Modal } from "../ui/Modal";
import { ChecklistStep } from "./ChecklistStep";

interface ChecklistTabProps {
  onToast: (message: string) => void;
  onShowSettings: () => void;
}

export function ChecklistTab({ onToast, onShowSettings }: ChecklistTabProps) {
  const [list, setList] = useState<GamingChecklist | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [resetting, setResetting] = useState(false);

  const apply = useCallback(
    (request: Promise<GamingChecklist>) =>
      request
        .then((next) => {
          setList(next);
          setError(null);
        })
        .catch((e) => setError(String(e))),
    [],
  );

  useEffect(() => {
    void apply(api.gamingChecklist());
  }, [apply]);
  useOnWindowFocus(() => void apply(api.gamingChecklist()));

  const exportMarkdown = () =>
    api
      .gamingExport()
      .then((path) => path && onToast(`Checklist guardada en ${path}`))
      .catch((e) => setError(String(e)));

  const ratio = list && list.total > 0 ? list.hechos / list.total : 0;

  return (
    <div className="flex flex-col gap-4">
      {error && <AlertBanner tone="danger">{error}</AlertBanner>}
      {!list && !error && <Skeleton className="h-[320px]" />}
      {list && (
        <>
          <Card className="flex flex-col gap-3">
            <div className="flex items-center justify-between gap-3 flex-wrap">
              <div className="flex items-baseline gap-2 flex-wrap">
                <span className="text-[13px] font-medium text-fg-primary tabular">
                  {list.hechos} de {list.total} pasos
                </span>
                {list.pasos.some((s) => s.opcional) && (
                  <span className="text-[12px] text-fg-secondary">sin contar los opcionales</span>
                )}
              </div>
              <div className="flex items-center gap-2 flex-wrap">
                <Button size="sm" onClick={() => void exportMarkdown()}>
                  <Download size={12} aria-hidden="true" />
                  Exportar a Markdown
                </Button>
                <Button size="sm" variant="ghost" onClick={() => setResetting(true)}>
                  <RotateCcw size={12} aria-hidden="true" />
                  Reiniciar checklist
                </Button>
              </div>
            </div>
            <progress className="sr-only" value={list.hechos} max={list.total}>
              {list.hechos} de {list.total}
            </progress>
            <div aria-hidden="true" className="h-2 rounded-full bg-elevated overflow-hidden">
              <div
                className="h-full w-full origin-left bg-accent transition-transform duration-200 ease-out"
                style={{ transform: `scaleX(${ratio})` }}
              />
            </div>
          </Card>

          <ol className="m-0 p-0 list-none flex flex-col gap-2">
            {list.pasos.map((step, i) => (
              <ChecklistStep
                key={step.id}
                number={i + 1}
                step={step}
                onMark={(done) => void apply(api.gamingMark(step.id, done))}
                onShowSettings={onShowSettings}
                onError={setError}
              />
            ))}
          </ol>
        </>
      )}

      {resetting && (
        <Modal
          title="Reiniciar checklist"
          maxWidthClass="max-w-[440px]"
          onClose={() => setResetting(false)}
          footer={
            <>
              <Button onClick={() => setResetting(false)}>Cancelar</Button>
              <Button
                variant="danger"
                onClick={() => {
                  setResetting(false);
                  void apply(api.gamingReset());
                }}
              >
                Reiniciar
              </Button>
            </>
          }
        >
          <p className="m-0 text-[13px] text-fg-secondary">
            Se desmarcan todos los pasos. No cambia nada en Windows.
          </p>
        </Modal>
      )}
    </div>
  );
}
