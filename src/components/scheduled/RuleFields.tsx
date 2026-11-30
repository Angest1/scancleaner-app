import { useTranslation } from "react-i18next";
import type {
  CleanProfile,
  CleanProfileRule,
  ScheduledCatalogRule,
} from "../../lib/ipcScheduledTypes";
import { categoryLabel } from "../../lib/labels";
import { tx } from "../../lib/messages";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { CheckRow, FieldGroup, NumberField } from "../ui/FormFields";

interface RuleFieldsProps {
  profile: CleanProfile;
  /** Copy already saved; promotions only apply to it. */
  stored: CleanProfile | null;
  catalog: ScheduledCatalogRule[];
  busy: boolean;
  onChange: (next: CleanProfile) => void;
  onPromote: (rule: ScheduledCatalogRule) => void;
  onDemote: (rule: ScheduledCatalogRule) => void;
}

export function RuleFields({
  profile,
  stored,
  catalog,
  busy,
  onChange,
  onPromote,
  onDemote,
}: RuleFieldsProps) {
  const { t } = useTranslation();
  const setRules = (reglas: CleanProfileRule[]) => onChange({ ...profile, reglas });
  const patch = (id: string, change: Partial<CleanProfileRule>) =>
    setRules(profile.reglas.map((r) => (r.ruleId === id ? { ...r, ...change } : r)));
  const included = new Set(profile.reglas.map((r) => r.ruleId));
  const ordered = [...catalog].sort(
    (a, b) =>
      Number(a.nivel !== "seguro") - Number(b.nivel !== "seguro") ||
      categoryLabel(a.categoria).localeCompare(categoryLabel(b.categoria)) ||
      tx(a.nombre).localeCompare(tx(b.nombre)),
  );

  return (
    <FieldGroup title={t("scheduled.rules.title", { count: profile.reglas.length })}>
      <div className="flex flex-col rounded-[10px] border border-border-subtle overflow-hidden">
        {ordered.map((rule) => {
          const pr = profile.reglas.find((r) => r.ruleId === rule.id);
          const savedRule = stored?.reglas.find((r) => r.ruleId === rule.id);
          const promoted = Boolean(savedRule?.promovidaEn);
          return (
            <div
              key={rule.id}
              className="px-3 py-2 border-b border-border-subtle last:border-b-0 flex flex-col gap-2"
            >
              <div className="flex items-start justify-between gap-3">
                <CheckRow
                  label={tx(rule.nombre)}
                  hint={categoryLabel(rule.categoria)}
                  checked={included.has(rule.id)}
                  onChange={(v) =>
                    setRules(
                      v
                        ? [
                            ...profile.reglas,
                            {
                              ruleId: rule.id,
                              antiguedadMinHoras: rule.defaultAgeHours,
                              umbralMb: null,
                              promovidaEn: null,
                            },
                          ]
                        : profile.reglas.filter((r) => r.ruleId !== rule.id),
                    )
                  }
                />
                <span className="flex flex-wrap justify-end gap-1.5 shrink-0">
                  {rule.requiresAdmin && <Badge>{t("scheduled.rules.needsAdmin")}</Badge>}
                  {rule.nivel === "revisar" && (
                    <Badge tone="warning">
                      {promoted ? t("scheduled.rules.automatic") : t("common.review")}
                    </Badge>
                  )}
                </span>
              </div>
              {pr && (
                <div className="sc-appear pl-6.5 flex items-center flex-wrap gap-x-4 gap-y-2">
                  {rule.supportsAge && (
                    <NumberField
                      label={t("scheduled.rules.minAge")}
                      value={
                        pr.antiguedadMinHoras === null
                          ? null
                          : Math.ceil(pr.antiguedadMinHoras / 24)
                      }
                      min={Math.ceil(rule.minAgeHours / 24)}
                      max={3650}
                      unit={t("common.days")}
                      placeholder="—"
                      onChange={(d) =>
                        patch(rule.id, { antiguedadMinHoras: d === null ? null : d * 24 })
                      }
                    />
                  )}
                  <NumberField
                    label={t("scheduled.rules.onlyAbove")}
                    value={pr.umbralMb}
                    min={1}
                    max={10_000_000}
                    unit="MB"
                    placeholder="—"
                    onChange={(mb) => patch(rule.id, { umbralMb: mb })}
                  />
                  {rule.nivel === "revisar" &&
                    (promoted ? (
                      <Button size="sm" disabled={busy} onClick={() => onDemote(rule)}>
                        {t("scheduled.rules.backToReport")}
                      </Button>
                    ) : savedRule ? (
                      <Button
                        size="sm"
                        variant="warning"
                        disabled={busy}
                        onClick={() => onPromote(rule)}
                      >
                        {t("scheduled.rules.automate")}
                      </Button>
                    ) : (
                      <span className="text-[11.5px] text-fg-secondary">
                        {t("scheduled.rules.reportOnly")}
                      </span>
                    ))}
                </div>
              )}
            </div>
          );
        })}
      </div>
    </FieldGroup>
  );
}
