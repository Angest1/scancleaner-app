import { Moon, Sun } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { ThemeMode } from "../../lib/theme";

interface ThemeToggleProps {
  resolved: ThemeMode;
  onToggle: () => void;
}

export function ThemeToggle({ resolved, onToggle }: ThemeToggleProps) {
  const { t } = useTranslation();
  const isDark = resolved === "dark";
  return (
    <button
      type="button"
      onClick={onToggle}
      title={isDark ? t("common.lightMode") : t("common.darkMode")}
      aria-label={isDark ? t("common.lightMode") : t("common.darkMode")}
      className="w-8 h-8 rounded-[9px] bg-elevated/85 border border-border-default hover:border-border-strong hover:bg-active grid place-items-center cursor-pointer shrink-0 transition-[background-color,border-color,transform] duration-140 active:scale-[0.97]"
    >
      {isDark ? (
        <Sun key="sun" size={14} className="sc-icon-swap text-warning" aria-hidden="true" />
      ) : (
        <Moon key="moon" size={14} className="sc-icon-swap text-accent" aria-hidden="true" />
      )}
    </button>
  );
}
