export type Art = {
  title?: string | null;
  category?: string | null;
  version?: string | null;
  icon?: string | null;
  backdrop?: string | null;
};
export const titleOf = (name: string, art?: Art) => art?.title?.trim() || name;
export function category(code?: string | null) {
  switch (code) {
    case "gd":
      return "Base game";
    case "gp":
      return "Update";
    case "ac":
      return "DLC";
    default:
      return code ? code.toUpperCase() : "PKG";
  }
}
export class Cache {
  private items = new Map<number, Art>();
  get(id: number) {
    return this.items.get(id);
  }
  put(id: number, art: Art) {
    this.items.delete(id);
    if (this.items.size >= 96)
      this.items.delete(this.items.keys().next().value!);
    const { title, version, category, icon } = art;
    this.items.set(id, { title, version, category, icon });
  }
}
export type Point = { ms: number; rate: number };
export function sample(history: Point[], ms: number, rate: number): Point[] {
  if (!Number.isFinite(rate) || rate < 0 || !Number.isFinite(ms) || ms <= 0)
    return history;
  const last = history.at(-1);
  if (last && ms <= last.ms) return history;
  return [...history.filter((p) => ms - p.ms <= 60000), { ms, rate }].slice(
    -180,
  );
}
export function graph(points: Point[]) {
  const now = points.at(-1)?.ms ?? 0;
  const max = Math.max(1, ...points.map((p) => p.rate));
  return points
    .map(
      (p, i) =>
        (i && p.ms - points[i - 1].ms < 2500 ? "L" : "M") +
        (300 - (now - p.ms) / 200).toFixed(2) +
        " " +
        (46 - (p.rate / max) * 42).toFixed(2),
    )
    .join(" ");
}
export function toggle(prev: Set<number>, id: number) {
  const next = new Set(prev);
  if (!next.delete(id)) next.add(id);
  return next;
}
export function phase(
  active: boolean,
  blocked?: string,
  paused?: boolean,
  done?: boolean,
) {
  if (active) return "Transferring";
  if (blocked) return blocked;
  if (paused) return "Awaiting confirmation";
  return done ? "Transfer reported complete" : "Ready";
}
export const resetsCheck = (patch: object) =>
  ["local", "ip", "port", "profile"].some((k) => k in patch);
