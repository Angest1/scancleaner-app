import type { ReactNode } from "react";

export const INPUT_CLASS =
  "h-8 px-2 rounded-[8px] bg-canvas border border-border-default text-[12.5px] text-fg-primary";

export function CheckRow({
  label,
  hint,
  checked,
  disabled,
  onChange,
}: {
  label: ReactNode;
  hint?: ReactNode;
  checked: boolean;
  disabled?: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <label className="flex items-start gap-2.5 cursor-pointer text-[12.5px] text-fg-primary">
      <input
        type="checkbox"
        className="mt-0.5 accent-accent w-4 h-4 shrink-0"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span className="min-w-0">
        {label}
        {hint && <span className="block text-[11.5px] text-fg-secondary">{hint}</span>}
      </span>
    </label>
  );
}

export function NumberField({
  label,
  value,
  min,
  max,
  unit,
  disabled,
  placeholder,
  onChange,
}: {
  label: string;
  value: number | null;
  min: number;
  max: number;
  unit?: string;
  disabled?: boolean;
  placeholder?: string;
  /** `null` when the field is left empty. */
  onChange: (next: number | null) => void;
}) {
  return (
    <label className="inline-flex items-center gap-2 text-[12.5px] text-fg-secondary">
      {label}
      <input
        type="number"
        min={min}
        max={max}
        disabled={disabled}
        placeholder={placeholder}
        className={`${INPUT_CLASS} w-[78px] mono disabled:opacity-45`}
        value={value ?? ""}
        onChange={(e) => {
          const n = Math.round(Number(e.target.value));
          onChange(e.target.value === "" || Number.isNaN(n) ? null : n);
        }}
      />
      {unit}
    </label>
  );
}

export function FieldGroup({ title, children }: { title: string; children: ReactNode }) {
  return (
    <fieldset className="m-0 p-0 border-0 min-w-0 flex flex-col gap-2.5">
      <legend className="p-0 mb-2 text-[13px] font-semibold text-fg-primary">{title}</legend>
      {children}
    </fieldset>
  );
}
