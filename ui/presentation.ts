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
      return "Unknown";
  }
}
export function fallback(code?: string | null) {
  return code === "gd"
    ? "base"
    : code === "gp"
      ? "update"
      : code === "ac"
        ? "dlc"
        : "unknown";
}
export function titleId(content: string) {
  return /^[A-Z]{2}\d{4}-([A-Z]{4}\d{5})_\d{2}-[A-Z0-9]{16}$/.exec(
    content,
  )?.[1];
}
export function canRemove(id: number, active: number | null) {
  return id !== active;
}
export async function copyField(
  value: string | undefined,
  write: (text: string) => Promise<void>,
) {
  if (!value) return "Unavailable";
  try {
    await write(value);
    return "Copied";
  } catch {
    return "Clipboard unavailable";
  }
}
export function average(bytes: number, ms: number) {
  return ms > 0 && bytes > 0 ? (bytes * 1000) / ms : null;
}
export function artSource(own?: string | null, shown?: string | null) {
  return own ? "Embedded" : shown ? "Inherited" : "Nexus fallback";
}
type Entry = { id: number; meta: { content_id: string } };
export class Cache {
  private items = new Map<number, Art>();
  private queued = new Map<number, string>();
  private bases = new Map<number, string>();
  private background?: { id: number; src: string };
  private listeners = new Set<() => void>();
  private revision = 0;
  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };
  snapshot = () => this.revision;
  private notify() {
    this.revision++;
    this.listeners.forEach((fn) => fn());
  }
  sync(rows: Entry[]) {
    this.queued = new Map(rows.map((row) => [row.id, row.meta.content_id]));
    this.notify();
  }
  get(id: number) {
    return this.items.get(id);
  }
  put(id: number, art: Art) {
    this.items.delete(id);
    this.bases.delete(id);
    if (this.items.size >= 96) {
      const oldest = this.items.keys().next().value!;
      this.items.delete(oldest);
      this.bases.delete(oldest);
      if (this.background?.id === oldest) this.background = undefined;
    }
    const { title, version, category, icon, backdrop } = art;
    this.items.set(id, { title, version, category, icon });
    const content = this.queued.get(id);
    if (category === "gd" && content && titleId(content))
      this.bases.set(id, content);
    if (this.background?.id === id) this.background = undefined;
    if (backdrop) this.background = { id, src: backdrop };
    this.notify();
  }
  own(id: number): Art {
    return {
      ...this.get(id),
      backdrop: this.background?.id === id ? this.background.src : undefined,
    };
  }
  resolve(id: number, own = this.own(id)): Art {
    const content = this.queued.get(id);
    if (
      !content ||
      !titleId(content) ||
      !["gp", "ac"].includes(own.category ?? "")
    )
      return own;
    // DLC has its own entitlement suffix. Keep territory, publisher, title and set exact.
    const matches = Array.from(this.bases).filter(([, base]) =>
      own.category === "gp"
        ? content === base
        : content.slice(0, 20) === base.slice(0, 20),
    );
    const current = matches.filter(([key]) => this.queued.has(key));
    if (current.length > 1) return own;
    const base = current.length ? this.own(current[0][0]) : undefined;
    const past = matches.filter(([key]) => !this.queued.has(key));
    // Never mix editions to fill a missing slot.
    const session =
      past.length === 1 && (!current.length || current[0][1] === past[0][1])
        ? this.own(past[0][0])
        : undefined;
    return {
      ...own,
      icon: own.icon || base?.icon || session?.icon,
      backdrop: own.backdrop || base?.backdrop || session?.backdrop,
    };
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
export function scale(points: Point[]) {
  const peak = Math.max(8, ...points.map((p) => p.rate / 1048576));
  return 2 ** Math.ceil(Math.log2(peak));
}
export function graph(points: Point[]) {
  const now = points.at(-1)?.ms ?? 0;
  const max = scale(points) * 1048576;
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
