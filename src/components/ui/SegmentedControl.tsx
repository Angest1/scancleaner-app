import { type ReactNode, useRef } from "react";
import { useSlidingThumb } from "../../hooks/useSlidingThumb";

export interface SegmentOption<T extends string> {
  value: T;
  label: string;
  icon?: ReactNode;
  count?: number;
}

interface SegmentedControlProps<T extends string> {
  options: SegmentOption<T>[];
  value: T;
  onChange: (value: T) => void;
  ariaLabel?: string;
  className?: string;
}

export function SegmentedControl<T extends string>({
  options,
  value,
  onChange,
  ariaLabel,
  className = "",
}: SegmentedControlProps<T>) {
  const trackRef = useRef<HTMLDivElement>(null);
  const thumbRef = useRef<HTMLSpanElement>(null);
  useSlidingThumb(trackRef, thumbRef, value);

  return (
    <div
      ref={trackRef}
      role="tablist"
      aria-label={ariaLabel}
      className={`relative inline-flex items-center gap-0.5 p-1 rounded-[10px] bg-elevated border border-border-default ${className}`}
    >
      <span
        ref={thumbRef}
        aria-hidden="true"
        className="sc-thumb rounded-[7px] bg-tile border border-border-default shadow-[0_2px_6px_-2px_rgba(32,28,76,0.16)]"
      />
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            role="tab"
            aria-selected={active}
            data-active={active}
            onClick={() => onChange(opt.value)}
            className={`relative inline-flex items-center gap-1.5 h-7 px-2.5 rounded-[7px] text-[12px] font-medium cursor-pointer transition-[color,transform] duration-140 active:scale-[0.97] bg-transparent border border-transparent ${
              active ? "text-fg-primary" : "text-fg-secondary hover:text-fg-primary"
            }`}
          >
            {opt.icon}
            <span>{opt.label}</span>
            {opt.count !== undefined && (
              <span className="mono text-[11px] text-fg-muted">{opt.count}</span>
            )}
          </button>
        );
      })}
    </div>
  );
}
