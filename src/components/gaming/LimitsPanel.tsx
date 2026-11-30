import { useEffect, useState } from "react";
import { api } from "../../lib/ipc";
import type { GamingLimits } from "../../lib/ipcGamingTypes";
import { Card } from "../ui/Card";
import { Disclosure } from "./Disclosure";
import { SourceList } from "./SourceList";

export function LimitsPanel({ onError }: { onError: (message: string) => void }) {
  const [limits, setLimits] = useState<GamingLimits | null>(null);

  useEffect(() => {
    api
      .gamingLimits()
      .then(setLimits)
      .catch((e) => onError(String(e)));
  }, [onError]);

  if (!limits) return null;
  return (
    <div className="border-t border-border-subtle pt-3">
      <Disclosure
        heading
        label="Lo que este apartado no hace y mitos comunes"
        className="text-[13px] font-semibold text-fg-secondary"
      >
        <Card className="flex flex-col gap-3">
          <ul className="m-0 pl-5 list-disc text-[12.5px] text-fg-primary flex flex-col gap-1">
            {limits.noHace.map((t) => (
              <li key={t}>{t}</li>
            ))}
          </ul>
          {limits.mitos.map((m) => (
            <div key={m.afirmacion} className="flex flex-col gap-1">
              <h3 className="m-0 text-[13px] font-medium text-fg-primary">{m.afirmacion}</h3>
              <p className="m-0 text-[12.5px] text-fg-secondary">{m.realidad}</p>
              <SourceList sources={m.fuentesDetalle} verified={m.verificado} onError={onError} />
            </div>
          ))}
        </Card>
      </Disclosure>
    </div>
  );
}
