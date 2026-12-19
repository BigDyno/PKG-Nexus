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
export type Presence =
  "Absent" | "Unknown" | { Present: { bytes: string | null } };
export type Inventory = {
  revision: number;
  automatic: boolean;
  phase:
    "Unavailable" | "Idle" | "Checking" | "Cancelled" | "Stale" | "Completed";
  checked: number | null;
  progress: [number, number];
  results: Record<string, Presence> | null;
};
export type Indicator = {
  label: string;
  hint: string;
  warning?: boolean;
  bytes?: string | null;
};
type CheckRow = Entry & { status: string; meta: { category?: string | null } };

export function consoleRows(
  rows: CheckRow[],
  results: Record<string, Presence>,
) {
  const bases = new Map<string, number>();
  const ids = new Set<string>();
  rows.forEach((row, index) => {
    const id = titleId(row.meta.content_id);
    if (!id) return;
    ids.add(id);
    if (
      row.meta.category === "gd" &&
      row.status === "Pending" &&
      !bases.has(id)
    )
      bases.set(id, index);
  });
  const indicators = new Map<number, Indicator>();
  function describe(row: CheckRow, index: number): Indicator {
    const id = titleId(row.meta.content_id);
    const kind = row.meta.category;
    if (!id || !kind || !["gd", "gp", "ac"].includes(kind))
      return {
        label: "Unknown",
        hint: "Reliable package category or title ID unavailable.",
      };
    const result = results[id];
    if (!result)
      return {
        label: "Not checked",
        hint: "Check the console to look up this title.",
      };
    if (result === "Unknown")
      return {
        label: "Unknown",
        hint: "Lookup unavailable. Check the receiver and refresh.",
      };
    const base = kind === "gd";
    if (result !== "Absent")
      return {
        label: base ? "Present" : "Base present",
        bytes: result.Present.bytes,
        hint: base
          ? "Title found. Exact package and version are unverified."
          : "Base title found. This does not confirm the update or DLC.",
      };
    if (base)
      return {
        label: "Not found",
        hint: "The receiver did not find this title.",
      };
    const queued = bases.get(id);
    if (queued === undefined)
      return {
        label: "Base not found",
        warning: true,
        hint: "Base title absent and no matching base is pending. Check the PS4 before installing.",
      };
    if (queued > index)
      return {
        label: "Base queued later",
        warning: true,
        hint: "The base is missing on the console. Consider moving the queued base before this package.",
      };
    return {
      label: "Base queued",
      hint: "Base title absent on the console. A matching base is pending earlier in the queue.",
    };
  }
  rows.forEach((row, index) => indicators.set(row.id, describe(row, index)));
  let present = 0,
    absent = 0,
    unknown = 0;
  for (const id of ids) {
    const result = results[id];
    if (result === "Absent") absent++;
    else if (result === "Unknown") unknown++;
    else if (result) present++;
  }
  return {
    indicators,
    total: ids.size,
    present,
    absent,
    unknown,
    unchecked: ids.size - present - absent - unknown,
  };
}

export const filters = [
  "All packages",
  "Title present",
  "Title not found",
  "Base present",
  "Dependency warnings",
  "Unknown or unchecked",
] as const;
export type Filter = (typeof filters)[number];

export function visibleRows<T extends Entry>(
  rows: T[],
  indicators: Map<number, Indicator>,
  filter: Filter,
) {
  if (filter === "All packages") return rows;
  return rows.filter((row) => {
    const item = indicators.get(row.id);
    switch (filter) {
      case "Title present":
        return item?.label === "Present";
      case "Title not found":
        return item?.label === "Not found";
      case "Base present":
        return item?.label === "Base present";
      case "Dependency warnings":
        return item?.warning === true;
      case "Unknown or unchecked":
        return (
          !item || item.label === "Unknown" || item.label === "Not checked"
        );
    }
  });
}

export function selectVisible(
  rows: Entry[],
  selected: Set<number>,
  checked: boolean,
) {
  const next = new Set(selected);
  for (const { id } of rows) {
    if (checked) next.add(id);
    else next.delete(id);
  }
  return next;
}

export function visibleSelection(
  rows: Entry[],
  selected: Set<number>,
  active: number | null,
) {
  return rows
    .filter((x) => selected.has(x.id) && canRemove(x.id, active))
    .map((x) => x.id);
}

export function consoleSummary(
  info: ReturnType<typeof consoleRows>,
  inventory: Inventory | undefined,
  verified: boolean,
) {
  const { total, present, absent, unknown, unchecked } = info;
  if (inventory?.phase === "Checking")
    return "Checking console · " + inventory.progress.join("/") + " titles";
  if (!total) return "No eligible title IDs";
  if (inventory?.phase === "Unavailable")
    return "Receiver unavailable · Reconnect";
  if (!verified)
    return (
      (inventory?.phase === "Stale" ? "Results stale · " : "") +
      "Test connection to check titles"
    );
  if (inventory?.phase === "Cancelled") return "Check cancelled";
  if (inventory?.phase === "Stale")
    return "Results stale · Refresh console check";
  if (inventory?.phase !== "Completed")
    return (
      total + " unique title" + (total === 1 ? "" : "s") + " · Not checked"
    );
  const time = inventory.checked
    ? new Date(inventory.checked * 1000).toLocaleTimeString([], {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
        hour12: false,
      })
    : "";
  return [
    unknown || unchecked ? "Partial results" : "Console check complete",
    time,
    present + (present === 1 ? " title present" : " titles present"),
    absent + (absent === 1 ? " title not found" : " titles not found"),
    unknown ? unknown + " unknown" : "",
    unchecked ? unchecked + " not checked" : "",
  ]
    .filter(Boolean)
    .join(" · ");
}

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
  transferStage?: string,
) {
  if (active) {
    if (transferStage === "Paused") return "Paused";
    if (transferStage === "Pausing") return "Pausing";
    if (transferStage === "Resuming") return "Resuming";
    return "Transferring";
  }
  if (blocked) return blocked;
  if (paused) return "Awaiting confirmation";
  return done ? "Transfer reported complete" : "Ready";
}
export const resetsCheck = (patch: object) =>
  ["local", "ip", "port", "profile"].some((k) => k in patch);

export function discoveryStatus(
  results: { receivers: unknown[] }[],
  networkOnly: boolean,
) {
  if (!results.length)
    return networkOnly
      ? "Discovery complete. No compatible receivers found."
      : "Discovery complete. No consoles or compatible receivers found. Check the interface or enter the address manually.";
  const count = results.reduce((n, h) => n + h.receivers.length, 0);
  return count
    ? "Discovery complete. Verified receivers · " +
        count +
        ". Select to test again."
    : "Discovery complete. No receiver verified.";
}
