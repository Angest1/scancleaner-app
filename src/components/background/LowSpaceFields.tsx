import { useEffect, useState } from "react";
import type { DriveInfo } from "../../lib/ipc";
import type { LowSpaceSettings, SpaceThreshold } from "../../lib/ipcBackgroundTypes";
import { CheckRow, FieldGroup, NumberField } from "../ui/FormFields";

interface LowSpaceFieldsProps {
  value: LowSpaceSettings;
  drives: DriveInfo[];
  onChange: (next: LowSpaceSettings) => void;
}

const inRange = (n: number | null, min: number, max: number): n is number =>
  n !== null && n >= min && n <= max;

/** Numbers are saved when the user leaves the field, and only if they are valid. */
function Limits({
  label,
  value,
  onChange,
}: {
  label: string;
  value: SpaceThreshold;
  onChange: (next: SpaceThreshold) => void;
}) {
  const [percent, setPercent] = useState<number | null>(value.percent);
  const [gb, setGb] = useState<number | null>(value.gb);

  useEffect(() => {
    setPercent(value.percent);
    setGb(value.gb);
  }, [value.percent, value.gb]);

  const commit = () => {
    if (!inRange(percent, 1, 90) || !inRange(gb, 0, 100_000)) {
      setPercent(value.percent);
      setGb(value.gb);
    } else if (percent !== value.percent || gb !== value.gb) {
      onChange({ ...value, percent, gb });
    }
  };

  return (
    <fieldset
      aria-label={label}
      className="m-0 p-0 border-0 flex items-center flex-wrap gap-3"
      onBlur={commit}
    >
      <NumberField
        label="Menos de"
        unit="%"
        min={1}
        max={90}
        value={percent}
        onChange={setPercent}
      />
      <NumberField label="o de" unit="GB" min={0} max={100_000} value={gb} onChange={setGb} />
    </fieldset>
  );
}

export function LowSpaceFields({ value, drives, onChange }: LowSpaceFieldsProps) {
  const fixed = drives.filter((d) => d.kind === "fixed" && d.available);
  const setDrive = (root: string, own: SpaceThreshold | null) => {
    const next = { ...value.drives };
    if (own) next[root] = own;
    else delete next[root];
    onChange({ ...value, drives: next });
  };

  return (
    <FieldGroup title="Poco espacio">
      <CheckRow
        label="Avisar cuando el espacio libre sea bajo"
        hint="Solo en la bandeja. Se usa el límite mayor de los dos, y como máximo un aviso al día por unidad salvo que siga bajando."
        checked={value.general.enabled}
        onChange={(enabled) => onChange({ ...value, general: { ...value.general, enabled } })}
      />
      {value.general.enabled && (
        <div className="pl-6.5 flex flex-col gap-2.5">
          <Limits
            label="Límite general"
            value={value.general}
            onChange={(general) => onChange({ ...value, general })}
          />
          {fixed.map((d) => {
            const root = d.rootPath;
            const own = value.drives[root];
            return (
              <div key={root} className="flex items-center flex-wrap gap-x-4 gap-y-2 min-h-8">
                <CheckRow
                  label={`Límite propio para ${root.slice(0, 2)}${d.label ? ` (${d.label})` : ""}`}
                  checked={Boolean(own)}
                  onChange={(on) => setDrive(root, on ? { ...value.general, enabled: true } : null)}
                />
                {own && (
                  <>
                    <CheckRow
                      label="Avisar"
                      checked={own.enabled}
                      onChange={(enabled) => setDrive(root, { ...own, enabled })}
                    />
                    {own.enabled && (
                      <Limits
                        label={`Límite de ${root.slice(0, 2)}`}
                        value={own}
                        onChange={(next) => setDrive(root, next)}
                      />
                    )}
                  </>
                )}
              </div>
            );
          })}
        </div>
      )}
    </FieldGroup>
  );
}
