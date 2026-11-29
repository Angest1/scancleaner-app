import { listen } from "@tauri-apps/api/event";
import { CalendarClock, ExternalLink, Plus } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { type DriveInfo, api } from "../../lib/ipc";
import type {
  CleanProfile,
  ScheduledCatalogRule,
  ScheduledState,
} from "../../lib/ipcScheduledTypes";
import { newProfileFrom } from "../../lib/scheduledFormat";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { AlertBanner } from "../ui/Feedback";
import { PreviewModal } from "./PreviewModal";
import { ProfileCard } from "./ProfileCard";
import { ProfileEditorModal } from "./ProfileEditorModal";

/** `enabling`: the dialog belongs to the activation flow, nothing is saved until confirmed. */
type Dialog =
  | { kind: "preview"; profile: CleanProfile; enabling: boolean }
  | { kind: "edit"; profile: CleanProfile; enabling: boolean };

export function ScheduledCleanSection({ drives }: { drives: DriveInfo[] }) {
  const [state, setState] = useState<ScheduledState | null>(null);
  const [catalog, setCatalog] = useState<ScheduledCatalogRule[]>([]);
  const [dialog, setDialog] = useState<Dialog | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(
    () =>
      api
        .scheduledState()
        .then(setState)
        .catch((e) => setError(String(e))),
    [],
  );

  useEffect(() => {
    void reload();
    api
      .scheduledCatalog()
      .then(setCatalog)
      .catch(() => {});
    let disposed = false;
    const unsubs: (() => void)[] = [];
    for (const name of ["scheduled-config-changed", "scheduled-run-finished"]) {
      listen(name, () => void reload())
        .then((off) => (disposed ? off() : unsubs.push(off)))
        .catch(() => {});
    }
    return () => {
      disposed = true;
      for (const off of unsubs) off();
    };
  }, [reload]);

  const run = (action: () => Promise<unknown>, done?: string) => {
    setBusy(true);
    setError(null);
    setNotice(null);
    action()
      .then(() => done && setNotice(done))
      .catch((e) => setError(String(e)))
      .finally(() => {
        setBusy(false);
        void reload();
      });
  };

  const toggle = () => {
    if (!state) return;
    if (state.enabled) {
      run(
        () => api.scheduledDisable(),
        "Limpieza programada desactivada. Se eliminaron sus tareas de Windows.",
      );
      return;
    }
    run(async () => {
      const profile = state.profiles[0] ?? (await api.scheduledDefaultProfile());
      setDialog({ kind: "preview", profile, enabling: true });
    });
  };

  const addProfile = () =>
    run(async () => {
      const profile = newProfileFrom(await api.scheduledDefaultProfile());
      setDialog({ kind: "edit", profile, enabling: false });
    });

  const save = async (profile: CleanProfile, enabling: boolean) => {
    if (enabling) {
      setDialog({ kind: "preview", profile, enabling });
      return;
    }
    await api.scheduledSaveProfile(profile);
    setDialog(null);
    setNotice("Perfil guardado.");
    await reload();
  };

  const enable = async (profile: CleanProfile) => {
    await api.scheduledEnable(profile);
    setDialog(null);
    setNotice("Limpieza programada activada.");
    await reload();
  };

  return (
    <Card className="flex flex-col gap-4">
      <div className="flex items-start justify-between gap-3">
        <div className="flex items-start gap-3">
          <div className="w-10 h-10 rounded-[12px] bg-accent-soft border border-accent-border grid place-items-center text-accent shrink-0">
            <CalendarClock size={18} aria-hidden="true" />
          </div>
          <div>
            <div className="flex items-center gap-2 flex-wrap">
              <h2 className="m-0 text-[15px] font-semibold text-fg-primary">Limpieza programada</h2>
              <Badge tone={state?.enabled ? "success" : "neutral"}>
                {state?.enabled ? "Activada" : "Desactivada"}
              </Badge>
            </div>
            <p className="m-0 mt-1 text-[12.5px] text-fg-secondary text-pretty max-w-[62ch]">
              Ejecuta solo reglas seguras en segundo plano con el Programador de tareas de Windows.
              Lo de nivel «revisar» se informa y lo decides tú.
            </p>
          </div>
        </div>
        <input
          type="checkbox"
          role="switch"
          aria-checked={state?.enabled ?? false}
          aria-label="Limpieza programada"
          className="mt-1 accent-accent w-4 h-4 shrink-0"
          checked={state?.enabled ?? false}
          disabled={busy || !state}
          onChange={toggle}
        />
      </div>

      {notice && <AlertBanner tone="success">{notice}</AlertBanner>}
      {error && <AlertBanner tone="danger">{error}</AlertBanner>}
      {state?.tasksError && (
        <AlertBanner tone="warning">
          No se pudo leer el Programador de tareas: {state.tasksError}
        </AlertBanner>
      )}
      {state?.warnings.map((w) => (
        <AlertBanner key={w} tone="warning">
          {w}
        </AlertBanner>
      ))}

      {state?.enabled && (
        <>
          {state.profiles.map((p) => (
            <ProfileCard
              key={p.id}
              profile={p}
              state={state}
              busy={busy}
              onRunNow={() =>
                run(
                  () => api.scheduledRunNow(p.id),
                  "Limpieza en curso. El resultado aparecerá en el historial.",
                )
              }
              onPause={(paused) => run(() => api.scheduledSetPaused(p.id, paused))}
              onPreview={() => setDialog({ kind: "preview", profile: p, enabling: false })}
              onEdit={() => setDialog({ kind: "edit", profile: p, enabling: false })}
              onDelete={() => run(() => api.scheduledDeleteProfile(p.id), "Perfil eliminado.")}
              onElevated={(on) => run(() => api.scheduledSetElevated(p.id, on))}
            />
          ))}
          <Button className="self-start" disabled={busy} onClick={addProfile}>
            <Plus size={13} aria-hidden="true" />
            Nuevo perfil
          </Button>
        </>
      )}

      <div className="rounded-[10px] bg-canvas border border-border-subtle px-3.5 py-2.5 flex items-center justify-between flex-wrap gap-2 text-[12px] text-fg-secondary">
        <span>
          El Sensor de almacenamiento de Windows puede estar activo a la vez sin conflicto.
        </span>
        <Button size="sm" variant="ghost" onClick={() => run(() => api.openStorageSense())}>
          <ExternalLink size={12} aria-hidden="true" />
          Abrir Sensor de almacenamiento
        </Button>
      </div>

      {dialog?.kind === "preview" && (
        <PreviewModal
          profile={dialog.profile}
          onConfirm={dialog.enabling ? () => enable(dialog.profile) : undefined}
          onEdit={
            dialog.enabling
              ? () => setDialog({ kind: "edit", profile: dialog.profile, enabling: true })
              : undefined
          }
          onClose={() => setDialog(null)}
        />
      )}
      {dialog?.kind === "edit" && (
        <ProfileEditorModal
          initial={dialog.profile}
          stored={state?.profiles.find((p) => p.id === dialog.profile.id) ?? null}
          catalog={catalog}
          drives={drives}
          saveLabel={dialog.enabling ? "Ver vista previa" : "Guardar perfil"}
          onSave={(p) => save(p, dialog.enabling)}
          onStoredChange={() => void reload()}
          onClose={() => setDialog(null)}
        />
      )}
    </Card>
  );
}
