import type { DuplicateGroup, DuplicateMember, DuplicateSelection } from "./ipcDuplicates";

/** Paths chosen to go, by group. */
export type Chosen = Map<number, Set<string>>;

export type KeepRule = "newest" | "oldest" | "shortest";

const COMPARE: Record<KeepRule, (a: DuplicateMember, b: DuplicateMember) => number> = {
  newest: (a, b) => b.modifiedTs - a.modifiedTs,
  oldest: (a, b) => a.modifiedTs - b.modifiedTs,
  shortest: (a, b) => a.path.length - b.path.length,
};

/** Every copy but one of each group. */
export function keepOne(groups: DuplicateGroup[], rule: KeepRule): Chosen {
  return new Map(
    groups.map((g) => {
      const keep = [...g.members].sort(
        (a, b) => COMPARE[rule](a, b) || a.path.localeCompare(b.path),
      )[0];
      return [g.id, new Set(g.members.filter((m) => m !== keep).map((m) => m.path))];
    }),
  );
}

/** The copies outside `folder` of the groups that have one inside. The other groups are left as is. */
export function keepInFolder(groups: DuplicateGroup[], folder: string): Chosen {
  const base = `${folder.replace(/[\\/]+$/, "").toLowerCase()}\\`;
  const chosen: Chosen = new Map();
  for (const g of groups) {
    const outside = g.members.filter((m) => !m.path.toLowerCase().startsWith(base));
    if (outside.length > 0 && outside.length < g.members.length) {
      chosen.set(g.id, new Set(outside.map((m) => m.path)));
    }
  }
  return chosen;
}

/** The last copy of a group that is not chosen cannot be chosen. */
export function canChoose(group: DuplicateGroup, chosen: Chosen, path: string): boolean {
  const set = chosen.get(group.id);
  return Boolean(set?.has(path)) || (set?.size ?? 0) < group.members.length - 1;
}

export function toggle(group: DuplicateGroup, chosen: Chosen, path: string): Chosen {
  if (!canChoose(group, chosen, path)) return chosen;
  const set = new Set(chosen.get(group.id));
  if (!set.delete(path)) set.add(path);
  return new Map(chosen).set(group.id, set);
}

export function toSelection(groups: DuplicateGroup[], chosen: Chosen): DuplicateSelection[] {
  return groups
    .map((g) => ({ groupId: g.id, paths: [...(chosen.get(g.id) ?? [])] }))
    .filter((s) => s.paths.length > 0);
}

export function totals(groups: DuplicateGroup[], chosen: Chosen) {
  let count = 0;
  let bytes = 0;
  for (const g of groups) {
    const n = chosen.get(g.id)?.size ?? 0;
    count += n;
    bytes += n * g.size;
  }
  return { count, bytes };
}
