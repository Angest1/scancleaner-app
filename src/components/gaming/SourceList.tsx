import { ExternalLink } from "lucide-react";
import { useTranslation } from "react-i18next";
import { api } from "../../lib/ipc";
import type { GamingSource, GamingVerification } from "../../lib/ipcGamingTypes";
import { tx } from "../../lib/messages";
import { Badge } from "../ui/Badge";
import { Disclosure } from "./Disclosure";

interface SourceListProps {
  sources: GamingSource[];
  verified?: GamingVerification;
  onError: (message: string) => void;
}

export function SourceList({ sources, verified, onError }: SourceListProps) {
  const { t } = useTranslation();
  return (
    <Disclosure label={t("gaming.sources.title", { count: sources.length })}>
      <ul className="sc-stagger m-0 p-0 list-none flex flex-col gap-1.5">
        {sources.map((s) => (
          <li key={s.url} className="text-[12px] text-fg-secondary">
            <span className="flex items-start gap-1.5">
              <Badge tone={s.tipo === "oficial" ? "accent" : "neutral"}>
                {s.tipo === "oficial" ? t("gaming.sources.official") : t("gaming.sources.contrast")}
              </Badge>
              <button
                type="button"
                title={s.url}
                onClick={() => api.gamingOpenSource(s.url).catch((e) => onError(String(e)))}
                className="inline-flex items-center gap-1 p-0 bg-transparent border-0 text-left text-[12px] text-accent underline underline-offset-2 cursor-pointer"
              >
                {tx(s.titulo)}
                <ExternalLink size={11} aria-hidden="true" className="shrink-0" />
              </button>
            </span>
            {s.nota && <span className="block mt-0.5">{tx(s.nota)}</span>}
          </li>
        ))}
        {verified && (
          <li className="text-[12px] text-fg-secondary">
            {t("gaming.sources.reviewed", { date: verified.fecha })}{" "}
            {verified.builds.length > 0
              ? t("gaming.sources.tested", { builds: verified.builds.join(", ") })
              : t("gaming.sources.untested")}
          </li>
        )}
      </ul>
    </Disclosure>
  );
}
