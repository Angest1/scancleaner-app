import { useVirtualizer } from "@tanstack/react-virtual";
import { useMemo, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useEntrance } from "../../hooks/useEntrance";
import { previewRow } from "../../hooks/useQuickLook";
import { type Chosen, canChoose } from "../../lib/duplicateSelect";
import { formatBytes, formatUnixTs } from "../../lib/format";
import type { DuplicateGroup, DuplicateMember } from "../../lib/ipcDuplicates";
import { Badge } from "../ui/Badge";
import { Card } from "../ui/Card";
import { PathDisplay } from "../ui/PathDisplay";

type Row = { group: DuplicateGroup; member: DuplicateMember | null };

interface DuplicateGroupsProps {
  groups: DuplicateGroup[];
  chosen: Chosen;
  onToggle: (group: DuplicateGroup, path: string) => void;
}

export function DuplicateGroups({ groups, chosen, onToggle }: DuplicateGroupsProps) {
  const { t } = useTranslation();
  const parentRef = useRef<HTMLDivElement>(null);
  const rowsIn = useEntrance(groups.length > 0, "groups");
  const rows = useMemo<Row[]>(
    () =>
      groups.flatMap((group) => [
        { group, member: null },
        ...group.members.map((member) => ({ group, member })),
      ]),
    [groups],
  );
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: (i) => (rows[i].member ? 40 : 44),
    overscan: 10,
    initialRect: { width: 800, height: 600 },
  });

  return (
    <Card padded={false} className="overflow-hidden">
      <div ref={parentRef} className="h-[560px] overflow-auto">
        <div className={`relative ${rowsIn}`} style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((item) => {
            const { group, member } = rows[item.index];
            return (
              <div
                key={member ? `${group.id}:${member.path}` : group.id}
                className="absolute inset-x-0 top-0"
                style={{ height: item.size, transform: `translateY(${item.start}px)` }}
              >
                <div
                  {...(member ? previewRow(member.path) : {})}
                  className={`h-full flex items-center gap-3 px-3.5 text-[12.5px] ${
                    member ? "" : "bg-elevated border-y border-border-subtle"
                  }`}
                >
                  {member ? (
                    <MemberCells
                      member={member}
                      checked={Boolean(chosen.get(group.id)?.has(member.path))}
                      disabled={!canChoose(group, chosen, member.path)}
                      onToggle={() => onToggle(group, member.path)}
                    />
                  ) : (
                    <>
                      <strong className="font-semibold text-fg-primary">
                        {t("duplicates.copies", { count: group.members.length })}
                      </strong>
                      <span className="mono text-fg-secondary">
                        {t("duplicates.each", { size: formatBytes(group.size) })}
                      </span>
                      <span className="ml-auto mono text-fg-primary">
                        {t("duplicates.wasted", { size: formatBytes(group.wasted) })}
                      </span>
                    </>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </Card>
  );
}

function MemberCells({
  member,
  checked,
  disabled,
  onToggle,
}: {
  member: DuplicateMember;
  checked: boolean;
  disabled: boolean;
  onToggle: () => void;
}) {
  const { t } = useTranslation();
  return (
    <>
      <input
        type="checkbox"
        className="accent-accent w-4 h-4 shrink-0"
        checked={checked}
        disabled={disabled}
        title={disabled ? t("duplicates.lastCopy") : undefined}
        aria-label={t("duplicates.select", { path: member.path })}
        onChange={onToggle}
      />
      <span className="mono text-fg-secondary shrink-0">{member.drive}</span>
      <div className="min-w-0 flex-1">
        <PathDisplay path={member.path} maxChars={96} />
      </div>
      {member.links > 1 && (
        <span title={t("duplicates.linksHint")}>
          <Badge tone="neutral">{t("duplicates.links", { count: member.links })}</Badge>
        </span>
      )}
      <span className="mono text-fg-secondary shrink-0 tabular-nums">
        {formatUnixTs(member.modifiedTs)}
      </span>
    </>
  );
}
