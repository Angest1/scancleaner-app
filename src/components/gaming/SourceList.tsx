import { ExternalLink } from "lucide-react";
import { api } from "../../lib/ipc";
import type { GamingSource, GamingVerification } from "../../lib/ipcGamingTypes";
import { Badge } from "../ui/Badge";
import { Disclosure } from "./Disclosure";

interface SourceListProps {
  sources: GamingSource[];
  verified?: GamingVerification;
  onError: (message: string) => void;
}

export function SourceList({ sources, verified, onError }: SourceListProps) {
  return (
    <Disclosure label={`Fuentes (${sources.length})`}>
      <ul className="m-0 p-0 list-none flex flex-col gap-1.5">
        {sources.map((s) => (
          <li key={s.url} className="text-[12px] text-fg-secondary">
            <span className="flex items-start gap-1.5">
              <Badge tone={s.tipo === "oficial" ? "accent" : "neutral"}>
                {s.tipo === "oficial" ? "Oficial" : "Contraste"}
              </Badge>
              <button
                type="button"
                title={s.url}
                onClick={() => api.gamingOpenSource(s.url).catch((e) => onError(String(e)))}
                className="inline-flex items-center gap-1 p-0 bg-transparent border-0 text-left text-[12px] text-accent underline underline-offset-2 cursor-pointer"
              >
                {s.titulo}
                <ExternalLink size={11} aria-hidden="true" className="shrink-0" />
              </button>
            </span>
            {s.nota && <span className="block mt-0.5">{s.nota}</span>}
          </li>
        ))}
        {verified && (
          <li className="text-[12px] text-fg-secondary">
            Fuentes revisadas el {verified.fecha}.{" "}
            {verified.builds.length > 0
              ? `Probado en Windows ${verified.builds.join(", ")}.`
              : "Sin probar en un equipo."}
          </li>
        )}
      </ul>
    </Disclosure>
  );
}
