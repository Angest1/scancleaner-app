import { RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useOnWindowFocus } from "../../hooks/useOnWindowFocus";
import { api } from "../../lib/ipc";
import type { GamingAction, GamingCard, GamingSettingsReport } from "../../lib/ipcGamingTypes";
import { Button } from "../ui/Button";
import { AlertBanner, Skeleton } from "../ui/Feedback";
import { Modal } from "../ui/Modal";
import { Disclosure } from "./Disclosure";
import { SettingCard } from "./SettingCard";

const GROUPS = [
  { id: "esenciales", title: "Esenciales" },
  { id: "hardware", title: "Según tu hardware y uso" },
] as const;

export function SettingsTab() {
  const [report, setReport] = useState<GamingSettingsReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [confirming, setConfirming] = useState<{ card: GamingCard; action: GamingAction } | null>(
    null,
  );

  const load = useCallback(() => {
    setLoading(true);
    return api
      .gamingSettings()
      .then((r) => {
        setReport(r);
        setError(null);
      })
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }, []);

  useEffect(() => {
    void load();
  }, [load]);
  useOnWindowFocus(() => void load());

  const open = (card: GamingCard, action: GamingAction) =>
    api.gamingOpen(card.id, action.indice).catch((e) => setError(String(e)));
  const request = (card: GamingCard, action: GamingAction) => {
    if (card.confirmar) setConfirming({ card, action });
    else void open(card, action);
  };

  const grid = (group: GamingCard["grupo"]) => (
    <div className="grid grid-cols-1 lg:grid-cols-2 gap-3">
      {(report?.tarjetas ?? [])
        .filter((c) => c.grupo === group)
        .map((c) => (
          <SettingCard key={c.id} card={c} onOpen={request} onError={setError} />
        ))}
    </div>
  );

  return (
    <div className="flex flex-col gap-5">
      <div className="flex items-start justify-between gap-3 flex-wrap">
        <p className="m-0 text-[12.5px] text-fg-secondary text-pretty max-w-[72ch]">
          ScanCleaner solo lee el estado y abre la página de Windows. Los cambios los haces tú.
        </p>
        <Button size="sm" onClick={() => void load()} disabled={loading}>
          <RefreshCw size={12} aria-hidden="true" className={loading ? "animate-spin" : ""} />
          Releer estados
        </Button>
      </div>
      {error && <AlertBanner tone="danger">{error}</AlertBanner>}
      {!report && loading && <Skeleton className="h-[320px]" />}

      {report && (
        <>
          {GROUPS.map((g) => (
            <section key={g.id} className="flex flex-col gap-2.5">
              <h2 className="m-0 text-[15px] font-semibold text-fg-primary">{g.title}</h2>
              {grid(g.id)}
            </section>
          ))}
          <Disclosure
            heading
            label="Avanzado (con riesgo)"
            className="text-[15px] font-semibold text-fg-primary"
          >
            {grid("avanzado")}
          </Disclosure>
        </>
      )}

      {confirming && (
        <Modal
          title={`${confirming.card.titulo}: confirma antes de abrir`}
          maxWidthClass="max-w-[520px]"
          onClose={() => setConfirming(null)}
          footer={
            <>
              <Button onClick={() => setConfirming(null)}>Cancelar</Button>
              <Button
                variant="danger"
                onClick={() => {
                  void open(confirming.card, confirming.action);
                  setConfirming(null);
                }}
              >
                Entiendo el riesgo, abrir
              </Button>
            </>
          }
        >
          <AlertBanner tone="danger">{confirming.card.confirmar}</AlertBanner>
          {confirming.card.avisos.map((a) => (
            <p key={a.texto} className="m-0 text-[12.5px] text-danger-text">
              {a.texto}
            </p>
          ))}
        </Modal>
      )}
    </div>
  );
}
