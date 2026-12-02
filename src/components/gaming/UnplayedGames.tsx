import { ExternalLink } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useEntrance } from "../../hooks/useEntrance";
import { formatBytes, formatUnixTs } from "../../lib/format";
import type { GamingAccess, InstalledGame } from "../../lib/ipcGamingTypes";
import { tx } from "../../lib/messages";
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
  const { t } = useTranslation();
  const [draft, setDraft] = useState<number | null>(days);
  // A new value from the app replaces the draft during the render, not in an effect: an effect
  // still pending on mount would undo what the user typed first.
  const [shownDays, setShownDays] = useState(days);
  if (days !== shownDays) {
    setShownDays(days);
    setDraft(days);
  }
  const rowsIn = useEntrance(games.length > 0);

  const commit = () => {
    if (draft === days) return;
    if (draft !== null && draft >= MIN_DAYS && draft <= MAX_DAYS) onChangeDays(draft);
    else setDraft(days);
  };

  return (
    <Card className="flex flex-col gap-3">
      <div className="flex items-start justify-between gap-3 flex-wrap">
        <div className="min-w-0">
          <h2 className="m-0 text-[15px] font-semibold text-fg-primary">{tx(access.titulo)}</h2>
          <p className="m-0 mt-1 text-[12.5px] text-fg-secondary text-pretty max-w-[72ch]">
            {tx(access.queHace)}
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
            label={t("gaming.unplayed.suggestAfter")}
            value={draft}
            min={MIN_DAYS}
            max={MAX_DAYS}
            unit={t("common.days")}
            onChange={setDraft}
          />
        </form>
      </div>

      <p className="m-0 text-[12.5px] text-warning-text">{t("gaming.unplayed.warning")}</p>

      {games.length === 0 ? (
        <p className="m-0 text-[12.5px] text-fg-secondary">
          {steamFound ? t("gaming.unplayed.noGames") : t("gaming.unplayed.noSteam")}
        </p>
      ) : (
        <ul className={`${rowsIn} m-0 p-0 list-none flex flex-col gap-1.5`}>
          {games.map((g) => (
            <li
              key={g.appId}
              className="px-3 py-2 rounded-[8px] bg-canvas flex items-center justify-between gap-3 flex-wrap"
            >
              <span className="min-w-0">
                <span className="flex items-center gap-1.5 flex-wrap text-[13px] font-medium text-fg-primary">
                  {g.nombre}
                  {g.sugerido && (
                    <Badge tone="warning">
                      {t("gaming.unplayed.notPlayed", { count: g.diasSinJugar ?? 0 })}
                    </Badge>
                  )}
                </span>
                <span className="block text-[12px] text-fg-secondary">
                  {g.ultimaPartida
                    ? t("gaming.unplayed.lastPlayed", { date: formatUnixTs(g.ultimaPartida) })
                    : t("gaming.unplayed.neverPlayed")}{" "}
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
        <span>{t("gaming.unplayed.howTo")}</span>
        {access.pasos.map((p) => (
          <span key={p}>{tx(p)}</span>
        ))}
      </div>
      {access.accionDisponible && access.accion && (
        <div>
          <Button size="sm" onClick={onOpen}>
            <ExternalLink size={12} aria-hidden="true" />
            {tx(access.accion.etiqueta)}
          </Button>
        </div>
      )}
      <SourceList sources={access.fuentesDetalle} verified={access.verificado} onError={onError} />
    </Card>
  );
}
