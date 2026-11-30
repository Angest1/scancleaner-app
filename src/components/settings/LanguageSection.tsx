import { Languages } from "lucide-react";
import { useTranslation } from "react-i18next";
import { LANGUAGES } from "../../lib/i18n";
import { Card } from "../ui/Card";
import { INPUT_CLASS } from "../ui/FormFields";

interface LanguageSectionProps {
  value: string;
  saving: boolean;
  onChange: (language: string) => void;
}

export function LanguageSection({ value, saving, onChange }: LanguageSectionProps) {
  const { t } = useTranslation();
  return (
    <Card className="flex items-center justify-between flex-wrap gap-3">
      <div className="flex items-start gap-3">
        <div className="w-10 h-10 rounded-[12px] bg-accent-soft border border-accent-border grid place-items-center text-accent shrink-0">
          <Languages size={18} aria-hidden="true" />
        </div>
        <div>
          <h2 className="m-0 text-[15px] font-semibold text-fg-primary">
            {t("settings.language.title")}
          </h2>
          <p className="m-0 mt-1 text-[12.5px] text-fg-secondary text-pretty max-w-[62ch]">
            {t("settings.language.hint")}
          </p>
        </div>
      </div>
      <select
        className={INPUT_CLASS}
        aria-label={t("settings.language.title")}
        value={value}
        disabled={saving}
        onChange={(e) => onChange(e.target.value)}
      >
        <option value="system">{t("settings.language.system")}</option>
        {Object.entries(LANGUAGES).map(([code, name]) => (
          <option key={code} value={code} lang={code}>
            {name}
          </option>
        ))}
      </select>
    </Card>
  );
}
