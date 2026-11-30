import { AlertTriangle, ExternalLink, Info, ShieldAlert } from "lucide-react";
import type { GamingAction, GamingCard, GamingStateValue } from "../../lib/ipcGamingTypes";
import { Badge, type BadgeTone } from "../ui/Badge";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { SourceList } from "./SourceList";

const STATE_LABEL: Record<GamingStateValue, string> = {
  activado: "Activado",
  desactivado: "Desactivado",
  "no-disponible": "No disponible",
  desconocido: "Desconocido",
};

const NOTICE = {
  info: { icon: Info, className: "text-fg-secondary" },
  aviso: { icon: AlertTriangle, className: "text-warning-text" },
  peligro: { icon: ShieldAlert, className: "text-danger-text font-medium" },
} as const;

/** Some states are not "on or off": the refresh rate and the power mode have their own words. */
function stateLabel(card: GamingCard): string {
  if (card.id === "bios") return "No se puede leer";
  if (card.estado.valor === "desconocido" || card.id === "modo-energia") return card.estado.detalle;
  if (card.id === "pantalla") {
    return card.estado.valor === "activado" ? "Al máximo" : "Por debajo del máximo";
  }
  return STATE_LABEL[card.estado.valor];
}

function stateTone(card: GamingCard): BadgeTone {
  if (card.estado.valor === "activado") return "success";
  return card.id === "pantalla" && card.estado.valor === "desactivado" ? "warning" : "neutral";
}

interface SettingCardProps {
  card: GamingCard;
  onOpen: (card: GamingCard, action: GamingAction) => void;
  onError: (message: string) => void;
}

export function SettingCard({ card, onOpen, onError }: SettingCardProps) {
  const showDetail = card.estado.valor !== "desconocido" && card.id !== "modo-energia";
  return (
    <Card className={`flex flex-col gap-2.5 ${card.subitems.length > 0 ? "lg:col-span-2" : ""}`}>
      <div className="flex items-start justify-between gap-2 flex-wrap">
        <h3 className="m-0 text-[13.5px] font-semibold text-fg-primary">{card.titulo}</h3>
        <div className="flex items-center gap-1.5 flex-wrap">
          <Badge tone={stateTone(card)}>{stateLabel(card)}</Badge>
          <Badge tone={card.grupo === "avanzado" ? "danger" : "accent"}>{card.recomendacion}</Badge>
        </div>
      </div>

      <p className="m-0 text-[12.5px] leading-relaxed text-fg-secondary text-pretty">
        {card.queHace}
      </p>
      {showDetail && card.estado.detalle && (
        <p className="m-0 text-[12.5px] text-fg-primary tabular">{card.estado.detalle}</p>
      )}

      {card.subitems.length > 0 && (
        <dl className="m-0 grid grid-cols-1 lg:grid-cols-2 gap-1.5">
          {card.subitems.map((s) => (
            <div
              key={s.titulo}
              className={`rounded-[8px] px-2.5 py-2 ${
                s.destacarSiHibrida ? "bg-accent-soft" : "bg-canvas"
              }`}
            >
              <dt className="text-[12.5px] font-medium text-fg-primary">{s.titulo}</dt>
              <dd className="m-0 mt-0.5 text-[12px] text-fg-secondary">{s.detalle}</dd>
            </div>
          ))}
        </dl>
      )}

      {card.avisos.map((a) => {
        const { icon: Icon, className } = NOTICE[a.nivel];
        return (
          <p key={a.texto} className={`m-0 flex items-start gap-1.5 text-[12.5px] ${className}`}>
            <Icon size={14} aria-hidden="true" className="shrink-0 mt-0.5" />
            {a.texto}
          </p>
        );
      })}

      {(card.requisitos || card.riesgo) && (
        <div className="text-[12px] text-fg-secondary flex flex-col gap-0.5">
          {card.requisitos && <span>Requisitos: {card.requisitos}</span>}
          {card.riesgo && <span>Riesgo: {card.riesgo}</span>}
        </div>
      )}

      <div className="mt-auto pt-1 flex flex-col gap-2">
        {card.accionesActivas.length > 0 && (
          <div className="flex items-center gap-2 flex-wrap">
            {card.accionesActivas.map((a) => (
              <Button key={a.indice} size="sm" onClick={() => onOpen(card, a)}>
                <ExternalLink size={12} aria-hidden="true" />
                {a.etiqueta}
              </Button>
            ))}
          </div>
        )}
        {!card.verificadoAqui && card.verificado.builds.length > 0 && (
          <p className="m-0 text-[12px] text-fg-secondary">
            TODO: verificar el acceso en tu versión de Windows.
          </p>
        )}
        <SourceList sources={card.fuentesDetalle} verified={card.verificado} onError={onError} />
      </div>
    </Card>
  );
}
