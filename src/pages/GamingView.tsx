import { ListChecks, SlidersHorizontal, Sparkles } from "lucide-react";
import { useState } from "react";
import { ChecklistTab } from "../components/gaming/ChecklistTab";
import { CleaningTab } from "../components/gaming/CleaningTab";
import { LimitsPanel } from "../components/gaming/LimitsPanel";
import { SettingsTab } from "../components/gaming/SettingsTab";
import { SegmentedControl } from "../components/ui/SegmentedControl";

type Tab = "cleaning" | "settings" | "checklist";

const TABS = [
  { value: "cleaning", label: "Limpieza", icon: <Sparkles size={13} aria-hidden="true" /> },
  { value: "settings", label: "Ajustes", icon: <SlidersHorizontal size={13} aria-hidden="true" /> },
  {
    value: "checklist",
    label: "Instalación fresca",
    icon: <ListChecks size={13} aria-hidden="true" />,
  },
] satisfies { value: Tab; label: string; icon: React.ReactNode }[];

export function GamingView({ onToast }: { onToast: (message: string) => void }) {
  const [tab, setTab] = useState<Tab>("cleaning");

  return (
    <div className="flex flex-col gap-4 pb-6">
      <div className="flex items-start justify-between flex-wrap gap-3">
        <div>
          <h1 className="m-0 text-[18px] font-semibold tracking-[-0.02em] text-fg-primary">
            Gaming
          </h1>
          <p className="m-0 mt-1 text-[13px] text-fg-secondary text-pretty max-w-[72ch]">
            Cachés de juegos, ajustes recomendados y guía de instalación fresca, con sus fuentes.
          </p>
        </div>
        <SegmentedControl
          ariaLabel="Apartados de Gaming"
          value={tab}
          onChange={setTab}
          options={TABS}
        />
      </div>

      <div key={tab} className="animate-view-in">
        {tab === "cleaning" && <CleaningTab onToast={onToast} />}
        {tab === "settings" && <SettingsTab />}
        {tab === "checklist" && (
          <ChecklistTab onToast={onToast} onShowSettings={() => setTab("settings")} />
        )}
      </div>

      <LimitsPanel onError={onToast} />
    </div>
  );
}
