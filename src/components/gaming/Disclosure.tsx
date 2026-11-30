import { ChevronDown } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { Collapse } from "../ui/Collapse";

interface DisclosureProps {
  label: string;
  /** Heading level the toggle belongs to; none for small inline lists. */
  heading?: boolean;
  className?: string;
  children: ReactNode;
}

/** Closed by default. Nothing inside can take focus while it is closed. */
export function Disclosure({ label, heading = false, className = "", children }: DisclosureProps) {
  const [open, setOpen] = useState(false);
  const panelId = useId();
  const toggle = (
    <button
      type="button"
      aria-expanded={open}
      aria-controls={panelId}
      onClick={() => setOpen((v) => !v)}
      className={`inline-flex items-center gap-1.5 min-h-7 px-1 -ml-1 rounded-[8px] bg-transparent border-0 text-left cursor-pointer transition-colors duration-140 hover:text-fg-primary ${
        className || "text-[12px] font-medium text-fg-secondary"
      }`}
    >
      {label}
      <ChevronDown
        size={13}
        aria-hidden="true"
        className={`shrink-0 transition-transform duration-200 ease-[var(--ease-out)] ${open ? "rotate-180" : ""}`}
      />
    </button>
  );
  return (
    <div className="flex flex-col items-stretch">
      {heading ? <h2 className="m-0">{toggle}</h2> : <div>{toggle}</div>}
      <div id={panelId} inert={!open}>
        <Collapse open={open}>
          <div className="pt-2">{children}</div>
        </Collapse>
      </div>
    </div>
  );
}
