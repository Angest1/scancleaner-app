import { ExternalLink } from "lucide-react";
import { useTranslation } from "react-i18next";
import { api } from "../../lib/ipc";
import type { GamingStep, GamingStepStatus } from "../../lib/ipcGamingTypes";
import { tx } from "../../lib/messages";
import { Badge, type BadgeTone } from "../ui/Badge";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { SourceList } from "./SourceList";

const STATUS: Record<GamingStepStatus, { label: string; tone: BadgeTone }> = {
  pendiente: { label: "gaming.step.pending", tone: "neutral" },
  "pendiente-reinicio": { label: "gaming.step.pendingRestart", tone: "warning" },
  hecho: { label: "gaming.step.done", tone: "success" },
  detectado: { label: "gaming.step.detected", tone: "success" },
};

interface ChecklistStepProps {
  number: number;
  step: GamingStep;
  onMark: (done: boolean) => void;
  onShowSettings: () => void;
  onError: (message: string) => void;
}

export function ChecklistStep({
  number,
  step,
  onMark,
  onShowSettings,
  onError,
}: ChecklistStepProps) {
  const { t } = useTranslation();
  const detected = step.estado === "detectado";
  const status = STATUS[step.estado];
  const card = step.ajuste;

  return (
    <li>
      <Card className="flex flex-col gap-2">
        <div className="flex items-start justify-between gap-3 flex-wrap">
          <label className="flex items-start gap-2.5 min-w-0 cursor-pointer">
            <input
              type="checkbox"
              className="mt-0.5 accent-accent w-4 h-4 shrink-0"
              checked={step.estado !== "pendiente"}
              disabled={detected}
              onChange={(e) => onMark(e.target.checked)}
            />
            <span className="min-w-0">
              <span className="block text-[13.5px] font-semibold text-fg-primary">
                {number}. {tx(step.titulo)}
              </span>
              <span className="block mt-0.5 text-[12.5px] text-fg-secondary text-pretty">
                {tx(step.explicacion)}
              </span>
            </span>
          </label>
          <div className="flex items-center gap-1.5 flex-wrap">
            {step.reinicio && step.estado === "pendiente" && (
              <Badge>{t("gaming.step.needsRestart")}</Badge>
            )}
            <Badge key={step.estado} tone={status.tone} className="sc-appear">
              {t(status.label)}
            </Badge>
          </div>
        </div>
        <div className="pl-6.5 flex flex-col gap-2">
          {(step.acciones.length > 0 || step.opcional) && (
            <div className="flex items-center gap-2 flex-wrap">
              {card &&
                step.acciones.map((a) => (
                  <Button
                    key={a.indice}
                    size="sm"
                    onClick={() => api.gamingOpen(card, a.indice).catch((e) => onError(String(e)))}
                  >
                    <ExternalLink size={12} aria-hidden="true" />
                    {tx(a.etiqueta)}
                  </Button>
                ))}
              {/* Risky cards are only opened from their own place, with their warnings. */}
              {step.opcional && (
                <Button size="sm" onClick={onShowSettings}>
                  {t("gaming.step.seeWarnings")}
                </Button>
              )}
            </div>
          )}
          <SourceList sources={step.fuentesDetalle} verified={step.verificado} onError={onError} />
        </div>
      </Card>
    </li>
  );
}
