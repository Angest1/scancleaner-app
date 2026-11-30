import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { api } from "../../lib/ipc";
import type { GamingLimits } from "../../lib/ipcGamingTypes";
import { tx } from "../../lib/messages";
import { Card } from "../ui/Card";
import { Disclosure } from "./Disclosure";
import { SourceList } from "./SourceList";

export function LimitsPanel({ onError }: { onError: (message: string) => void }) {
  const { t } = useTranslation();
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
        label={t("gaming.limits.title")}
        className="text-[13px] font-semibold text-fg-secondary"
      >
        <Card className="sc-stagger flex flex-col gap-3">
          <ul className="m-0 pl-5 list-disc text-[12.5px] text-fg-primary flex flex-col gap-1">
            {limits.noHace.map((text) => (
              <li key={text}>{tx(text)}</li>
            ))}
          </ul>
          {limits.mitos.map((m) => (
            <div key={m.afirmacion} className="flex flex-col gap-1">
              <h3 className="m-0 text-[13px] font-medium text-fg-primary">{tx(m.afirmacion)}</h3>
              <p className="m-0 text-[12.5px] text-fg-secondary">{tx(m.realidad)}</p>
              <SourceList sources={m.fuentesDetalle} verified={m.verificado} onError={onError} />
            </div>
          ))}
        </Card>
      </Disclosure>
    </div>
  );
}
