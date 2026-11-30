import { ExternalLink } from "lucide-react";
import { useEffect, useState } from "react";
import { formatBytes, formatUnixTs } from "../../lib/format";
import type { GamingAccess, InstalledGame } from "../../lib/ipcGamingTypes";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { NumberField } from "../ui/FormFields";
import { SourceList } from "./SourceList";

const MIN_DAYS = 1;
const MAX_DAYS = 3650;

interface UnplayedGamesProps {
  games: InstalledGame[];
  days: number;
  access: GamingAccess;
  steamFound: boolean;
  onChangeDays: (days: number) => void;
  onOpen: () => void;
  onError: (message: string) => void;
}

/** Read-only list: nothing here can delete a game. */
export function UnplayedGames({
  games,
  days,
  access,
  steamFound,
  onChangeDays,
  onOpen,
  onError,
}: UnplayedGamesProps) {
  const [draft, setDraft] = useState<number | null>(days);
  useEffect(() => setDraft(days), [days]);

  const commit = () => {
    if (draft === days) return;
    if (draft !== null && draft >= MIN_DAYS && draft <= MAX_DAYS) onChangeDays(draft);
    else setDraft(days);
  };

  return (
    <Card className="flex flex-col gap-3">
      <div className="flex items-start justify-between gap-3 flex-wrap">
        <div className="min-w-0">
          <h2 className="m-0 text-[15px] font-semibold text-fg-primary">{access.titulo}</h2>
          <p className="m-0 mt-1 text-[12.5px] text-fg-secondary text-pretty max-w-[72ch]">
            {access.queHace}
          </p>
        </div>
        <form
          onBlur={commit}
          onSubmit={(e) => {
            e.preventDefault();
            commit();
          }}
        >
          <NumberField
            label="Sugerir si llevan"
            value={draft}
            min={MIN_DAYS}
            max={MAX_DAYS}
            unit="días"
            onChange={setDraft}
          />
        </form>
      </div>

      <p className="m-0 text-[12.5px] text-warning-text">
        Al desinstalar puedes perder partidas guardadas locales y mods si el juego no usa
        sincronización en la nube.
      </p>

      {games.length === 0 ? (
        <p className="m-0 text-[12.5px] text-fg-secondary">
          {steamFound
            ? "Steam no tiene juegos instalados."
            : "No se detectó Steam. Otros launchers están pendientes de verificar."}
        </p>
      ) : (
        <ul className="m-0 p-0 list-none flex flex-col gap-1.5">
          {games.map((g) => (
            <li
              key={g.appId}
              className="px-3 py-2 rounded-[8px] bg-canvas flex items-center justify-between gap-3 flex-wrap"
            >
              <span className="min-w-0">
                <span className="flex items-center gap-1.5 flex-wrap text-[13px] font-medium text-fg-primary">
                  {g.nombre}
                  {g.sugerido && <Badge tone="warning">Sin jugar hace {g.diasSinJugar} días</Badge>}
                </span>
                <span className="block text-[12px] text-fg-secondary">
                  {g.ultimaPartida
                    ? `Última partida: ${formatUnixTs(g.ultimaPartida)}`
                    : "Sin partidas registradas"}{" "}
                  · {g.biblioteca}
                </span>
              </span>
              <span className="mono text-[12.5px] font-medium text-fg-primary tabular">
                {formatBytes(g.sizeBytes)}
              </span>
            </li>
          ))}
        </ul>
      )}

      <div className="text-[12.5px] text-fg-secondary flex flex-col gap-0.5">
        <span>Para desinstalar:</span>
        {access.pasos.map((p) => (
          <span key={p}>{p}</span>
        ))}
      </div>
      {access.accionDisponible && access.accion && (
        <div>
          <Button size="sm" onClick={onOpen}>
            <ExternalLink size={12} aria-hidden="true" />
            {access.accion.etiqueta}
          </Button>
        </div>
      )}
      <SourceList sources={access.fuentesDetalle} verified={access.verificado} onError={onError} />
    </Card>
  );
}
