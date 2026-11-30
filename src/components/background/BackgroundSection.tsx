import { ExternalLink, PanelBottom } from "lucide-react";
import { useEffect, useState } from "react";
import { type AppSettings, type DriveInfo, api } from "../../lib/ipc";
import type { AutostartStatus, CloseAction } from "../../lib/ipcBackgroundTypes";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { AlertBanner } from "../ui/Feedback";
import { CheckRow, INPUT_CLASS } from "../ui/FormFields";
import { LowSpaceFields } from "./LowSpaceFields";

interface BackgroundSectionProps {
  settings: AppSettings;
  saving: boolean;
  drives: DriveInfo[];
  onUpdate: (patch: Partial<AppSettings>) => void;
}

const CLOSE_ACTIONS: { value: CloseAction; label: string }[] = [
  { value: "ask", label: "Preguntar" },
  { value: "tray", label: "Minimizar a la bandeja" },
  { value: "exit", label: "Salir" },
];

export function BackgroundSection({ settings, saving, drives, onUpdate }: BackgroundSectionProps) {
  const [autostart, setAutostart] = useState<AutostartStatus | null>(null);
  const startsWithWindows = settings.startWithWindowsTray;

  // The entry is written when the option is saved.
  useEffect(() => {
    if (saving) return;
    if (!startsWithWindows) return setAutostart(null);
    const read = () =>
      api
        .autostartStatus()
        .then(setAutostart)
        .catch(() => {});
    void read();
    // The user may come back from the Task Manager.
    window.addEventListener("focus", read);
    return () => window.removeEventListener("focus", read);
  }, [startsWithWindows, saving]);

  return (
    <Card className="flex flex-col gap-4">
      <div className="flex items-start gap-3">
        <div className="w-10 h-10 rounded-[12px] bg-accent-soft border border-accent-border grid place-items-center text-accent shrink-0">
          <PanelBottom size={18} aria-hidden="true" />
        </div>
        <div>
          <h2 className="m-0 text-[15px] font-semibold text-fg-primary">Segundo plano</h2>
          <p className="m-0 mt-1 text-[12.5px] text-fg-secondary text-pretty max-w-[62ch]">
            Las limpiezas programadas se ejecutan aunque ScanCleaner esté cerrada.
          </p>
        </div>
      </div>

      <label className="flex items-center justify-between flex-wrap gap-3 text-[12.5px] text-fg-primary">
        Al cerrar la ventana
        <select
          className={INPUT_CLASS}
          value={settings.closeAction}
          onChange={(e) => onUpdate({ closeAction: e.target.value as CloseAction })}
        >
          {CLOSE_ACTIONS.map((a) => (
            <option key={a.value} value={a.value}>
              {a.label}
            </option>
          ))}
        </select>
      </label>

      <CheckRow
        label="Minimizar a la bandeja en vez de a la barra de tareas"
        checked={settings.minimizeToTray}
        onChange={(minimizeToTray) => onUpdate({ minimizeToTray })}
      />
      <CheckRow
        label="Iniciar con Windows"
        hint="Arranca en la bandeja, sin ventana."
        checked={startsWithWindows}
        onChange={(startWithWindowsTray) => onUpdate({ startWithWindowsTray })}
      />
      {autostart?.disabledByUser && (
        <AlertBanner
          tone="warning"
          action={
            <Button size="sm" onClick={() => void api.openStartupApps().catch(() => {})}>
              <ExternalLink size={12} aria-hidden="true" />
              Abrir aplicaciones de inicio
            </Button>
          }
        >
          El inicio de ScanCleaner está desactivado en el Administrador de tareas. Solo tú puedes
          volver a activarlo ahí.
        </AlertBanner>
      )}
      <CheckRow
        label="Mantener el índice actualizado en segundo plano"
        hint="Si lo desactivas, la bandeja solo muestra el ícono y los cambios se sincronizan al abrir la ventana."
        checked={settings.keepIndexInBackground}
        onChange={(keepIndexInBackground) => onUpdate({ keepIndexInBackground })}
      />

      <div className="border-t border-border-subtle" />

      <LowSpaceFields
        value={settings.lowSpace}
        drives={drives}
        onChange={(lowSpace) => onUpdate({ lowSpace })}
      />
    </Card>
  );
}
