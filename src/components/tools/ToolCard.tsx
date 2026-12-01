import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Badge } from "../ui/Badge";
import { Card } from "../ui/Card";

interface ToolCardProps {
  id: string;
  title: string;
  /** What the reading says; text of the system or a figure, never a guess. */
  status: ReactNode;
  statusTone?: "neutral" | "warning" | "success";
  explanation: string;
  risk: string;
  children?: ReactNode;
  actions: ReactNode;
}

/** A tool of Windows: its state, what it is, the risk and the actions that open the native tool. */
export function ToolCard({
  id,
  title,
  status,
  statusTone = "neutral",
  explanation,
  risk,
  children,
  actions,
}: ToolCardProps) {
  const { t } = useTranslation();
  return (
    <section aria-labelledby={`${id}-title`} className="flex">
      <Card className="flex flex-col gap-3 w-full">
        <div className="flex items-start justify-between gap-3 flex-wrap">
          <h3 id={`${id}-title`} className="m-0 text-[14px] font-semibold text-fg-primary">
            {title}
          </h3>
          <Badge tone={statusTone}>{status}</Badge>
        </div>
        <p className="m-0 text-[12.5px] leading-relaxed text-fg-secondary">{explanation}</p>
        {children}
        <p className="m-0 text-[12px] leading-relaxed text-fg-secondary">
          <strong className="text-fg-primary">{t("nativeTools.riskLabel")}</strong> {risk}
        </p>
        <div className="flex gap-2 flex-wrap">{actions}</div>
      </Card>
    </section>
  );
}
