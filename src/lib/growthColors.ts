// Colours of the treemap when it shows growth. The arrows and the signed size drawn on the tiles
// carry the same information, so colour is never the only signal.

const GREW = [229, 72, 77];
const SHRANK = [48, 164, 108];
const STEADY = [87, 97, 117];

export type GrowthMap = Map<string, number>;

export function growthKey(path: string): string {
  return path.replace(/[\/]+$/, "").toLowerCase();
}

export function growthColor(delta: number | undefined): string {
  if (!delta) return `rgb(${STEADY.join(",")})`;
  // 10 GB or more has the strongest shade.
  const strength = Math.min(1, Math.log10(1 + Math.abs(delta) / 1_048_576) / 4);
  const t = 0.35 + 0.65 * strength;
  const to = delta > 0 ? GREW : SHRANK;
  const mix = STEADY.map((c, i) => Math.round(c + (to[i] - c) * t));
  return `rgb(${mix.join(",")})`;
}
