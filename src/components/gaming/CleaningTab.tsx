import { ExternalLink } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useOnWindowFocus } from "../../hooks/useOnWindowFocus";
import { formatBytes, formatUnixTs } from "../../lib/format";
import { api } from "../../lib/ipc";
import type { GamingAccess, GamingCleaningReport } from "../../lib/ipcGamingTypes";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { AlertBanner, Skeleton } from "../ui/Feedback";
import { Disclosure } from "./Disclosure";
import { GamingRules } from "./GamingRules";
import { SourceList } from "./SourceList";
import { UnplayedGames } from "./UnplayedGames";

const GAMES = "juegos-sin-jugar";

export function CleaningTab({ onToast }: { onToast: (message: string) => void }) {
  const [report, setReport] = useState<GamingCleaningReport | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(
    () =>
      api
        .gamingCleaning()
        .then((r) => {
          setReport(r);
          setError(null);
        })
        .catch((e) => setError(String(e))),
    [],
  );
  useEffect(() => {
    void load();
  }, [load]);
  useOnWindowFocus(() => void load());

  const open = (id: string) => api.gamingOpen(id, 0).catch((e) => setError(String(e)));
  const changeDays = (days: number) =>
    api
      .gamingSetUnplayedDays(days)
      .then(load)
      .catch((e) => setError(String(e)));

  if (!report) {
    return error ? (
      <AlertBanner tone="danger">{error}</AlertBanner>
    ) : (
      <Skeleton className="h-[320px]" />
    );
  }
  const games = report.accesos.find((a) => a.id === GAMES);

  return (
    <div className="flex flex-col gap-5">
      {error && <AlertBanner tone="danger">{error}</AlertBanner>}
      {report.juego.enJuego && (
        <AlertBanner tone="warning">
          Hay un juego o una aplicación a pantalla completa en curso: la limpieza gaming espera.
        </AlertBanner>
      )}

      <section className="flex flex-col gap-2.5">
        <h2 className="m-0 text-[15px] font-semibold text-fg-primary">
          Cachés con herramienta nativa
        </h2>
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-3">
          {report.accesos
            .filter((a) => a.id !== GAMES)
            .map((a) => (
              <AccessCard
                key={a.id}
                access={a}
                shaderNotice={report.avisoShaders}
                onOpen={() => void open(a.id)}
                onError={setError}
              />
            ))}
        </div>
      </section>

      <GamingRules
        candidates={report.candidatos}
        shaderNotice={report.avisoShaders}
        onToast={onToast}
        onError={setError}
        onDone={() => void load()}
      />

      {games && (
        <UnplayedGames
          games={report.juegos}
          days={report.diasSinJugar}
          access={games}
          steamFound={report.steamDetectado}
          onOpen={() => void open(GAMES)}
          onError={setError}
          onChangeDays={(days) => void changeDays(days)}
        />
      )}

      <Disclosure
        heading
        label={`Desactivadas hasta verificarlas (${report.pendientes.length})`}
        className="text-[13px] font-semibold text-fg-secondary"
      >
        <Card className="flex flex-col gap-3">
          {report.pendientes.map((p) => (
            <div key={p.id} className="flex flex-col gap-1">
              <h3 className="m-0 text-[13px] font-medium text-fg-primary">{p.nombre}</h3>
              <p className="m-0 text-[12px] text-fg-secondary text-pretty">{p.motivo}</p>
              <SourceList
                sources={p.fuentes}
                verified={p.verificado ?? undefined}
                onError={setError}
              />
            </div>
          ))}
        </Card>
      </Disclosure>
    </div>
  );
}

interface AccessCardProps {
  access: GamingAccess;
  shaderNotice: string;
  onOpen: () => void;
  onError: (message: string) => void;
}

function AccessCard({ access, shaderNotice, onOpen, onError }: AccessCardProps) {
  return (
    <Card className="flex flex-col gap-2.5">
      <div className="flex items-start justify-between gap-2 flex-wrap">
        <h3 className="m-0 text-[13.5px] font-semibold text-fg-primary">{access.titulo}</h3>
        {access.sizeBytes !== null && (
          <span className="text-[12px] text-fg-secondary tabular">
            <strong className="mono text-fg-primary">{formatBytes(access.sizeBytes)}</strong>
            {access.lastModifiedTs !== null &&
              ` · modificada ${formatUnixTs(access.lastModifiedTs)}`}
          </span>
        )}
      </div>
      <p className="m-0 text-[12.5px] leading-relaxed text-fg-secondary text-pretty">
        {access.queHace}
      </p>
      {access.avisoShaders && <p className="m-0 text-[12.5px] text-warning-text">{shaderNotice}</p>}
      <ol className="m-0 pl-5 list-decimal text-[12.5px] text-fg-primary flex flex-col gap-0.5">
        {access.pasos.map((p) => (
          <li key={p}>{p}</li>
        ))}
      </ol>
      <div className="mt-auto pt-1 flex flex-col gap-2">
        {access.accion && access.accionDisponible && (
          <div>
            <Button size="sm" onClick={onOpen}>
              <ExternalLink size={12} aria-hidden="true" />
              {access.accion.etiqueta}
            </Button>
          </div>
        )}
        {access.accion && !access.accionDisponible && (
          <p className="m-0 text-[12px] text-fg-secondary">
            TODO: verificar el acceso en tu versión de Windows.
          </p>
        )}
        <SourceList
          sources={access.fuentesDetalle}
          verified={access.verificado}
          onError={onError}
        />
      </div>
    </Card>
  );
}
