import { useTranslation } from "react-i18next";
import { Card } from "../ui/Card";
import { CheckRow } from "../ui/FormFields";

interface ExplorerMenuSectionProps {
  enabled: boolean;
  onChange: (enabled: boolean) => void;
}

/** "Analyze with ScanCleaner" in the context menu of Explorer. */
export function ExplorerMenuSection({ enabled, onChange }: ExplorerMenuSectionProps) {
  const { t } = useTranslation();
  return (
    <Card>
      <CheckRow
        label={t("explorerMenu.title")}
        hint={t("explorerMenu.hint")}
        checked={enabled}
        onChange={onChange}
      />
    </Card>
  );
}
