import {
  discoveryStatus,
  average,
  artSource,
  canRemove,
  consoleRows,
  filters,
  visibleRows,
  visibleSelection,
  selectVisible,
  type Filter,
  consoleSummary,
  type Inventory,
  type Indicator,
  type Presence,
  copyField,
  titleId,
  titleOf,
  phase,
  resetsCheck,
  toggle,
} from "./presentation";
import {
  Badge,
  cache,
  useArtwork,
  PackageLabel,
  Thumb,
  useHero,
} from "./artwork";
import { Parcel, Trace } from "./visuals";
import mark from "../branding/nexus.svg";
import {
  useMemo,
  useState,
  useEffect,
  useRef,
  memo,
  createContext,
  useContext,
} from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import "./style.css";
import { Recovery } from "./recovery";
import {
  type Fault,
  activitySummary,
  describeFault,
  callbackStatus,
} from "./diagnostics";

function speed(n: number) {
  return (n / 1048576).toFixed(2) + " MiB/s";
}
function Metric({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <small>{label}</small>
      <strong>{value}</strong>
    </div>
  );
}
type Adapter = { ip: string; name: string };
type Settings = {
  local: string;
  ip: string;
  port: number;
  profile: "Rawblue" | "Classic";
  diagnostics: boolean;
  recursive: boolean;
  automatic: boolean;
  auto_check: boolean;
  notify: boolean;
};
type Detection = {
  profile: Settings["profile"];
  version: string | null;
  capabilities?: { receiver_log: string; pause_resume?: string };
};
type FoundReceiver = { ip: string; port: number; detection: Detection };
type DiscoveryHit = {
  ip: string;
  console: {
    hostname: string | null;
    availability: string;
    app: string | null;
    title: string | null;
  } | null;
  receivers: FoundReceiver[];
};
type Progress = {
  percent: number;
  eta: number | null;
  received: number | null;
};
type Report = {
  stage: string;
  elapsed_ms: number;
  fault: Fault | null;
  control_fault?: Fault | null;
  pause_supported?: boolean | null;
  task_id: number | null;
  connections: number | null;
  requests: number;
  served: number;
  rate: number;
  progress: Progress | null;
};
type Meta = {
  category?: string | null;
  name: string;
  size: number;
  content_id: string;
};
type Row = {
  historical: boolean;
  id: number;
  meta: Meta;
  status: string;
  percent: number;
  elapsed_ms: number;
  fault: Fault | null;
};
type Preview = [string, Fault | null, Meta | null];
type View = {
  restored: boolean;
  storage: "Ready" | "Saving" | "Review" | "Unavailable" | "Uncertain";
  sealing: boolean;
  inventory: Inventory;
  remembered: boolean;
  detection: Detection | null;
  discovery_progress: ["Native" | "Verify" | "Network", number, number] | null;
  verified: [Settings, number] | null;
  summary: {
    total: number;
    completed: number;
    skipped: number;
    verified: number;
    bytes: number;
    percent: number;
    remaining: number;
    finished_ms: number;
    finished_bytes: number;
  };
  rows: Row[] | null;
  revision: number;
  active: number | null;
  blocked: number | null;
  paused: boolean;
  stopping: boolean;
  scanning: boolean;
  scan_id: number;
  results: number;
  counts: {
    visited: number;
    found: number;
    skipped: number;
    duplicates: number;
    cancelled: boolean;
    limited: boolean;
  };
  dragging: boolean;
  report: Report | null;
  entries: { time: number; event: string; fault: Fault | null }[];
  logging: boolean;
  protocol_available: boolean;
};

const faults: Record<string, string> = {
  Interface:
    "Select a private IPv4 interface. Refresh after changing networks.",
  Address:
    "Enter a different host on the selected private subnet and a port from 1 to 65535.",
  Unverified: "Test the selected receiver before checking titles.",
  NoTitles: "No eligible title IDs in this queue.",
  SubnetTooLarge:
    "This network exceeds 254 hosts. Enter the console IP and port manually.",
  FileType: "Select a regular .pkg file without links or special paths.",
  FileAccess: "Cannot read this package. Check access and the network share.",
  Limit: "Queue limit reached. Select fewer packages (2,048 maximum).",
  Settings: "Cannot save preferences. Check local app data permissions.",
  QueueStorage: "Queue storage is unavailable. Transfers are blocked.",
  Changed: "File changed since selection. Remove it and add it again.",
  DrainTimeout:
    "An HTTP request was still open at shutdown. Check Downloads on the console.",
  Header:
    "Invalid header, content ID or size. Choose a complete, single PS4 package.",
  Bind: "Cannot serve on this interface. Check that the adapter is still connected.",
  Network: "Cannot reach the console. Check RPI, the address and the port.",
  Timeout: "RPI timed out. Check the console and LAN connection.",
  Protocol: "Unexpected RPI reply. Check the port and receiver profile.",
  Rejected: "RPI declined the request. Check the console for details.",
  Unsupported: "This receiver does not support pause or resume.",
  UnknownSubmission:
    "RPI did not confirm a task ID. Check the console before retrying.",
  ProgressUnavailable:
    "RPI progress unavailable. Check the console before retrying.",
  Expired: "The sharing window expired. Check the console before retrying.",
  Busy: "Wait for the current operation to finish.",
  NoPackage: "The selection changed. Check the package before installing.",
  CancelUnconfirmed:
    "Sharing stopped. Check the console because RPI did not confirm cancellation.",
  Cancelled: "The transfer was cancelled.",
  Internal: "The operation failed. Restart PKG Nexus and try again.",
};
const events: Record<string, string> = {
  Draining: "Finishing package requests",
  Revalidating: "Rechecking package",
  SettingsFailed: "Preferences unavailable",
  ScanCancelled: "Scan cancelled",
  QueueUpdated: "Queue updated",
  QueueStopped: "Queue stop requested",
  Added: "Added packages to queue",
  Checked: "File check finished",
  TaskbarUnavailable: "Windows taskbar update unavailable",
  Ready: "Ready for a local transfer",
  Testing: "Testing the RPI connection",
  Connected: "RPI connection verified",
  ConnectionFailed: "Connection failed",
  Selected: "Package header validated",
  Cleared: "Selection cleared",
  SelectionFailed: "Selection failed",
  Checking: "Checking the receiver",
  Submitting: "Submitting package URL",
  Waiting: "Waiting for console progress",
  Initializing: "Waiting for receiver to initialize transfer statistics",
  Tracking: "Receiving console progress",
  Pausing: "Pausing task on console",
  Paused: "Transfer paused on console",
  Resuming: "Resuming task on console",
  Reconnecting: "Retrying progress checks",
  ReportedComplete: "Console reported 100%",
  Stopping: "Requesting task stop",
  Stopped: "Sharing stopped",
  Failed: "Transfer failed",
};
function bytes(n: number) {
  const units = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
  const i = Math.min(6, Math.max(0, Math.floor(Math.log2(n || 1) / 10)));
  return (
    (n / 1024 ** i).toLocaleString(undefined, {
      maximumFractionDigits: i ? 2 : 0,
    }) +
    " " +
    units[i]
  );
}
function duration(n: number | null | undefined) {
  if (n == null) return "—";
  return [Math.floor(n / 3600), Math.floor(n / 60) % 60, n % 60]
    .map((v) => String(v).padStart(2, "0"))
    .join(":");
}
const icons = {
  settings: "M3 7h5m4 0h9M3 17h9m4 0h5M8 4v6h4V4ZM12 14v6h4v-6Z",
  down: "m6 9 6 6 6-6",
  close: "M6 6l12 12M6 18 18 6",

  console:
    "M4 4h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2M8 21h8M12 18v3",
  box: "M12 2l9 5v10l-9 5-9-5V7z M3 7l9 5 9-5M12 12v10M7.5 4.5l9 5",
  activity: "M2 12h5l3-9 4 18 3-9h5",
  log: "M4 5h16M4 12h16M4 19h10",
  shield: "M12 2l8 3v6c0 5-4 9-8 11-4-2-8-6-8-11V5z M8.5 11.5l2.5 2.5 5-5",
  refresh: "M3 11a9 9 0 0 1 15-6l3 3m0-6v6h-6m6 5a9 9 0 0 1-15 6l-3-3m0 6v-6h6",
  plus: "M5 12h14M12 5v14",
  folder:
    "M3 6a2 2 0 0 1 2-2h5l3 3h6a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2ZM3 10h18",
  send: "M3 3l19 9-19 9 4-9zM7 12h15",
};
function Icon({ name }: { name: keyof typeof icons }) {
  return (
    <svg
      aria-hidden="true"
      width="19"
      height="19"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={icons[name]} />
    </svg>
  );
}

const status: Record<string, string> = {
  Pending: "Queued",
  RetryPending: "Retry · confirm",
  UserVerified: "Verified by you",
  Transferring: "Transferring",
  ReportedComplete: "Transfer reported complete",
  Failed: "Failed",
  Cancelled: "Cancelled",
  Uncertain: "Outcome uncertain",
  Skipped: "Skipped",
};
function idText(m: Meta) {
  const id = m.content_id.slice(7, 16);
  return (/^[A-Z]{4}[0-9]{5}$/.test(id) ? id + " · " : "") + m.content_id;
}
function Results({
  items,
  finish,
  busy,
  error,
}: {
  items: Preview[];
  error: string;
  finish: (ids: number[]) => void;
  busy: boolean;
}) {
  const valid = items.flatMap(([, , file], i) => (file ? [i] : []));
  const [picks, pick] = useState(new Set<number>());
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog
      ref={ref}
      onCancel={(e) => {
        e.preventDefault();
        finish([]);
      }}
      aria-label="Scan results"
    >
      {error && <span className="bad">{error}</span>}
      <h2>
        <Icon name="folder" />
        Scan results{" "}
        <small>
          {valid.length} valid of {items.length}
        </small>
      </h2>
      <div className="line">
        <button onClick={() => pick(new Set(valid))}>Select all</button>
        <button onClick={() => pick(new Set())}>Deselect all</button>
        <span className="spacer" />
        <small>{picks.size} selected</small>
      </div>
      <div className="results">
        {items.map(([name, f, m], i) => (
          <label key={i}>
            <input
              type="checkbox"
              disabled={!m}
              checked={picks.has(i)}
              onChange={() => pick(toggle(picks, i))}
            />
            <span className="grow">
              {name}
              <small className={f ? "bad" : ""}>
                {m ? idText(m) : describeFault(f, faults)}
              </small>
            </span>
            {m && bytes(m.size)}
          </label>
        ))}
      </div>
      <div className="line">
        <span className="spacer" />
        <button disabled={busy} onClick={() => finish([])}>
          Dismiss
        </button>
        <button
          disabled={busy || !picks.size}
          className="primary"
          onClick={() => finish(valid.filter((i) => picks.has(i)))}
        >
          Add selected
        </button>
      </div>
    </dialog>
  );
}

const LivePercent = createContext(0);
function ActiveProgress({ name }: { name: string }) {
  const value = useContext(LivePercent);
  return (
    <>
      {" "}
      · {Math.floor(value)}%
      <progress aria-label={name} value={value} max="100" />
    </>
  );
}
type Popup = { id: number; x: number; y: number; details: boolean };
function PackagePopup({
  indicator,
  checked,
  row,
  active,
  popup,
  close,
  details,
  notify,
  remove,
}: {
  row: Row;
  indicator: Indicator;
  checked: number | null;
  active: number | null;
  popup: Popup;
  close: () => void;
  details: () => void;
  notify: (text: string) => void;
  remove: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [location, locate] = useState("Loading…");
  const { id, meta, status: state, fault } = row;
  const tid = titleId(meta.content_id);
  const art = useArtwork(id),
    own = cache.own(id);
  useEffect(() => {
    const el = dialog.current!;
    el.showModal();
    if (popup.details && row.historical) locate("Historical record");
    else if (popup.details)
      void invoke<string>("package_folder", { id, open: false }).then(
        locate,
        () => locate("Unavailable"),
      );
    else {
      el.style.left =
        Math.max(6, Math.min(popup.x, innerWidth - el.offsetWidth - 6)) + "px";
      el.style.top =
        Math.max(6, Math.min(popup.y, innerHeight - el.offsetHeight - 6)) +
        "px";
    }
    return () => el.close();
  }, [id, popup, row.historical]);
  function copy(text: string) {
    void copyField(text, (t) => navigator.clipboard.writeText(t)).then(notify);
    close();
  }
  function open() {
    void invoke("package_folder", { id, open: true }).catch(() =>
      notify("Cannot open folder · Check file or share availability"),
    );
    close();
  }
  const invalid =
    typeof fault === "string" &&
    ["FileAccess", "Changed", "FileType", "Header"].includes(fault);
  return (
    <dialog
      ref={dialog}
      aria-label={popup.details ? "Package details" : "Package actions"}
      className={popup.details ? "details" : "popup"}
      onCancel={close}
      onClick={(e) => {
        if (e.target === dialog.current) close();
      }}
      onKeyDown={(e) => {
        if (popup.details || !["ArrowUp", "ArrowDown"].includes(e.key)) return;
        e.preventDefault();
        const buttons = Array.from(
          e.currentTarget.querySelectorAll<HTMLButtonElement>("button:enabled"),
        );
        buttons[
          (buttons.indexOf(document.activeElement as HTMLButtonElement) +
            (e.key === "ArrowDown" ? 1 : -1) +
            buttons.length) %
            buttons.length
        ].focus();
      }}
    >
      {popup.details ? (
        <>
          <div className="line">
            <Thumb art={art} />
            <div className="grow">
              <small>Package details</small>
              <strong>{titleOf(meta.name, art)}</strong>
            </div>
            <Badge art={art} />
          </div>
          <dl>
            {Object.entries({
              "Friendly title": art?.title,
              Filename: meta.name,
              "Title ID": tid,
              "Content ID": meta.content_id,
              Version: art?.version,
              Size: bytes(meta.size),
              Validation: row.historical
                ? "Historical record"
                : invalid
                  ? "Recheck failed"
                  : "Passed at intake",
              Transfer: status[state],
              "Console check": indicator.label + " · " + indicator.hint,
              ...(checked && indicator.label !== "Not checked"
                ? {
                    "Last queue check": new Date(
                      checked * 1000,
                    ).toLocaleString(),
                  }
                : {}),
              ...(indicator.bytes != null
                ? {
                    "Reported application size":
                      bytes(Number(indicator.bytes)) +
                      " (" +
                      BigInt(indicator.bytes).toLocaleString() +
                      " bytes)",
                  }
                : {}),
              "Source folder": location,
              Thumbnail: artSource(own.icon, art?.icon),
              Background: artSource(own.backdrop, art?.backdrop),
            }).map(([label, value]) => (
              <div key={label}>
                <dt>{label}</dt>
                <dd>{value || "Unavailable"}</dd>
              </div>
            ))}
          </dl>
          <div className="line">
            <button disabled={row.historical} onClick={open}>
              Open containing folder
            </button>
            <span className="spacer" />
            <button className="primary" onClick={close}>
              Close
            </button>
          </div>
        </>
      ) : (
        <>
          <button disabled={row.historical} onClick={open}>
            Open containing folder
          </button>
          <button onClick={() => copy(meta.name)}>Copy filename</button>
          {tid && <button onClick={() => copy(tid)}>Copy title ID</button>}
          <button onClick={details}>View package details</button>
          <button
            className="danger"
            disabled={!canRemove(id, active)}
            onClick={() => {
              close();
              remove();
            }}
          >
            Remove from queue
          </button>
        </>
      )}
    </dialog>
  );
}
const List = memo(function List({
  filtered,
  indicators,
  checked,
  rows,
  active,
  selected,
  setSelected,
  edit,
}: {
  rows: Row[];
  filtered: boolean;
  indicators: Map<number, Indicator>;
  checked: number | null;
  active: number | null;
  selected: Set<number>;
  setSelected: (s: Set<number>) => void;
  edit: (op: unknown) => void;
}) {
  const [over, hover] = useState<number | null>(null);
  const [popup, pop] = useState<Popup | null>(null);
  const row = popup && rows.find((r) => r.id === popup.id);
  const [notice, notify] = useState("");
  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => notify(""), 3000);
    return () => clearTimeout(timer);
  }, [notice]);
  const movable = rows.filter((x) => x.id !== active);
  const move = (id: number, target: number) => {
    if (!filtered && target && target !== id && target !== active)
      edit({ Move: { id, target } });
  };
  return (
    <div className="list">
      {notice && (
        <div role="status" className="toast">
          {notice}
        </div>
      )}
      {popup && row && (
        <PackagePopup
          key={String(popup.details)}
          popup={popup}
          indicator={indicators.get(row.id)!}
          checked={checked}
          row={row}
          active={active}
          details={() => pop({ ...popup, details: true })}
          close={() => pop(null)}
          notify={notify}
          remove={() => edit({ Remove: [row.id] })}
        />
      )}

      <div className="columns head">
        <input
          aria-label="Select all visible inactive packages"
          type="checkbox"
          disabled={!movable.length}
          checked={!!movable.length && movable.every((x) => selected.has(x.id))}
          onChange={(e) =>
            setSelected(selectVisible(movable, selected, e.target.checked))
          }
        />
        <span>Package</span>
        <span>Size</span>
        <span>Status</span>
        <span>Order</span>
      </div>
      {rows.map((row, i) => {
        const {
          id,
          meta,
          status: s,
          percent,
          fault,
          elapsed_ms,
          historical,
        } = row;
        const fixed = id === active;
        const indication = indicators.get(id)!;
        const invalid =
          typeof fault === "string" &&
          ["Changed", "FileAccess", "Header", "FileType"].includes(fault);
        return (
          <div
            data-id={id}
            onContextMenu={(e) => {
              e.preventDefault();
              pop({ id, x: e.clientX, y: e.clientY, details: false });
            }}
            onKeyDown={(e) => {
              if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
                e.preventDefault();
                const rect = e.currentTarget.getBoundingClientRect();
                pop({
                  id,
                  x: rect.left + 64,
                  y: rect.top + 14,
                  details: false,
                });
              }
            }}
            key={id}
            className={
              "columns item " +
              (over === id
                ? "over "
                : fixed
                  ? "current "
                  : selected.has(id)
                    ? "picked "
                    : "")
            }
          >
            <input
              aria-label={"Select " + meta.name}
              type="checkbox"
              disabled={fixed}
              checked={!fixed && selected.has(id)}
              onChange={() => setSelected(toggle(selected, id))}
            />
            {historical ? (
              <div className="file">
                <strong>{meta.name}</strong>
                <small>{meta.content_id}</small>
              </div>
            ) : (
              <PackageLabel
                id={id}
                name={meta.name}
                content={meta.content_id}
              />
            )}
            <div>
              {bytes(meta.size)}
              <small className={invalid ? "bad" : "ok"}>
                {historical
                  ? "History"
                  : invalid
                    ? "Recheck failed"
                    : "✓ Valid"}
              </small>
            </div>
            <div
              className={
                s === "Uncertain"
                  ? "uncertain"
                  : s === "Cancelled"
                    ? "cancelled"
                    : s === "Failed"
                      ? "bad"
                      : s === "ReportedComplete"
                        ? "ok"
                        : ""
              }
            >
              <span className={"status " + s}>
                <i />
                {s === "ReportedComplete" ? "Transferred" : status[s]}
              </span>{" "}
              {historical ? null : fixed ? (
                <ActiveProgress name={meta.name} />
              ) : (
                <>· {Math.floor(percent)}%</>
              )}
              {s === "ReportedComplete" && elapsed_ms > 0 && (
                <small>
                  {bytes((meta.size * 1000) / elapsed_ms)}/s ·{" "}
                  {duration(Math.round(elapsed_ms / 1000))}
                </small>
              )}
              {!fixed && !historical && (
                <progress aria-label={meta.name} value={percent} max="100" />
              )}
              <small
                className={
                  "console-result" + (indication.warning ? " warning" : "")
                }
                title={indication.hint}
              >
                <span aria-hidden="true">{indication.warning ? "⚠" : "◉"}</span>{" "}
                {indication.label}
              </small>
            </div>
            <div className="order">
              <span
                className="handle"
                role="button"
                aria-disabled={fixed || filtered}
                tabIndex={fixed || filtered ? -1 : 0}
                aria-label={"Reorder " + meta.name + " with up and down arrows"}
                onKeyDown={(e) => {
                  const target = rows[i + (e.key === "ArrowUp" ? -1 : 1)];
                  if (
                    !fixed &&
                    target &&
                    ["ArrowUp", "ArrowDown"].includes(e.key)
                  ) {
                    e.preventDefault();
                    move(id, target.id);
                  }
                }}
                title={
                  filtered
                    ? "Choose All packages to reorder"
                    : "Drag or use arrow keys"
                }
                onPointerDown={(e) => {
                  if (!fixed && !filtered)
                    e.currentTarget.setPointerCapture(e.pointerId);
                }}
                onPointerMove={(e) => {
                  if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
                  const list = e.currentTarget.closest(".list")!;
                  const box = list.getBoundingClientRect();
                  if (e.clientY < box.top + 48) list.scrollTop -= 14;
                  if (e.clientY > box.bottom - 22) list.scrollTop += 14;
                  const to = Number(
                    document
                      .elementFromPoint(e.clientX, e.clientY)
                      ?.closest<HTMLElement>("[data-id]")?.dataset.id,
                  );
                  hover(to && to !== active ? to : null);
                }}
                onPointerUp={() => {
                  if (over && !fixed) move(id, over);
                  hover(null);
                }}
                onPointerCancel={() => hover(null)}
              >
                ⠿
              </span>
              {[-1, 1].map((d) => (
                <button
                  key={d}
                  aria-label={"Move " + meta.name + (d < 0 ? " up" : " down")}
                  disabled={
                    filtered ||
                    fixed ||
                    !rows[i + d] ||
                    rows[i + d]?.id === active
                  }
                  onClick={() => move(id, rows[i + d].id)}
                >
                  {d < 0 ? "↑" : "↓"}
                </button>
              ))}
              <button
                aria-label={"Remove " + meta.name}
                disabled={fixed}
                onClick={() => edit({ Remove: [id] })}
              >
                ×
              </button>
            </div>
            {fault && (
              <div className="rowerror">{describeFault(fault, faults)}</div>
            )}
          </div>
        );
      })}
    </div>
  );
});
type LogView = {
  text: string;
  summary: string;
  retrieved: number;
  version: string;
};
function ReceiverLogs({
  version,
  close,
}: {
  version: string | null;
  close: () => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const [data, setData] = useState<LogView | null>(null);
  const [status, setStatus] = useState(
    "Historical receiver output may contain private details.",
  );
  const [loading, load] = useState(false);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  async function refreshLogs() {
    load(true);
    setData(null);
    setStatus("Loading receiver logs…");
    try {
      const result = await invoke<LogView | null>("receiver_logs");
      setData(result);
      setStatus(
        !result
          ? "Receiver logs unavailable"
          : result.text
            ? "Untrusted text · Copy shares only line and event counts."
            : "No entries",
      );
    } catch (e) {
      setStatus("Could not load receiver logs · " + describeFault(e, faults));
    } finally {
      load(false);
    }
  }
  return (
    <dialog
      className="receiver-logs"
      aria-label="Receiver logs"
      ref={ref}
      onClose={close}
    >
      <div className="line">
        <h2>Receiver logs · rawblue33 {data?.version ?? version}</h2>
        <span className="spacer" />
        <button
          aria-label="Close receiver logs"
          onClick={() => ref.current?.close()}
        >
          <Icon name="close" />
        </button>
      </div>
      <div className="line">
        <button disabled={loading} onClick={() => void refreshLogs()}>
          Refresh Receiver Logs
        </button>
        <button
          disabled={!data}
          onClick={async () =>
            setStatus(
              await copyField(data?.summary, (t) =>
                navigator.clipboard.writeText(t),
              ),
            )
          }
        >
          Copy sanitized summary
        </button>
      </div>
      {data && (
        <small>
          Retrieved {new Date(data.retrieved * 1000).toLocaleString()}
        </small>
      )}
      <pre tabIndex={0} onCopy={(e) => e.preventDefault()}>
        {data?.text}
      </pre>
      <small role="status">{status}</small>
    </dialog>
  );
}

function App() {
  const modal = useRef<HTMLDialogElement>(null);
  const [expanded, expand] = useState(false);
  const [logs, showLogs] = useState(false);
  const [interfaces, setInterfaces] = useState<Adapter[]>([]);
  const [settings, set] = useState<Settings>({
    local: "",
    ip: "",
    port: 12801,
    profile: "Rawblue",
    diagnostics: false,
    recursive: false,
    automatic: false,
    auto_check: true,
    notify: false,
  });
  const [loaded, load] = useState(false);
  const [disconnected, disconnect] = useState(false);
  const [filter, setFilter] = useState<Filter>("All packages");
  const [receiverOpen, openReceiver] = useState(false);
  const finder = useRef<HTMLDialogElement>(null);
  const [searching, search] = useState(false);
  const [found, showFound] = useState<DiscoveryHit[]>([]);
  const [discoveryMessage, message] = useState("");
  const [checking, setChecking] = useState(false);
  const inventoryRev = useRef<number | null>(null);
  const [inventoryResults, setInventoryResults] = useState<
    Record<string, Presence>
  >({});
  const [testing, test] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, alert] = useState("");
  const [view, setView] = useState<View | null>(null);
  const [rows, show] = useState<Row[]>([]);
  const [selected, select] = useState(new Set<number>());
  const [preview, previewSet] = useState<Preview[]>([]);
  const rev = useRef<number | null>(null);
  const lastActive = useRef<number | null>(null);
  const tick = useRef(0);
  const scanId = useRef(-1);
  const active = view?.active ?? null;
  const storageError =
    view?.storage === "Unavailable"
      ? "Queue storage unavailable. Close other Nexus instances and check local app data permissions, then restart."
      : view?.storage === "Uncertain"
        ? "Queue save unconfirmed. New transfers blocked. Preserve the queue files and check console Downloads."
        : "";
  const queueLocked =
    !!storageError || !!view?.sealing || view?.storage === "Review";
  const r = view?.report,
    p = r?.progress,
    c = view?.counts;
  const [last, setLast] = useState<number | null>(null);
  const current = rows.find((x) => x.id === active),
    blocked = rows.find((x) => x.id === view?.blocked);
  const recent = rows.find(
    (x) => x.id === last && x.status === "ReportedComplete",
  );
  const focus = current ?? blocked ?? recent;
  const hero = useHero(active, focus?.id ?? null);
  const checkingNow = checking || view?.inventory?.phase === "Checking";
  const locked =
    checking ||
    (checkingNow && !view?.inventory?.automatic) ||
    !loaded ||
    !!active ||
    !!view?.paused ||
    testing ||
    searching ||
    busy;
  const ready =
    settings.ip &&
    interfaces.some((a) => a.ip === settings.local) &&
    Number.isInteger(settings.port) &&
    settings.port > 0 &&
    settings.port <= 65535;
  function change(patch: Partial<Settings>) {
    const next = { ...settings, ...patch };
    set(next);
    alert("");
    if (resetsCheck(patch)) disconnect(false);
    if (!("diagnostics" in patch))
      void invoke("save_settings", {
        settings: {
          ...next,
          port:
            Number.isInteger(next.port) && next.port > 0 && next.port <= 65535
              ? next.port
              : 0,
        },
      }).catch(() => alert(faults.Settings));
  }
  function refresh() {
    invoke<Adapter[]>("adapters")
      .then(setInterfaces)
      .catch(() => alert(faults.Interface));
  }
  async function update() {
    const ticket = ++tick.current;
    const next = await invoke<View>("snapshot", {
      revision: rev.current,
      inventoryRevision: inventoryRev.current,
    });
    if (ticket !== tick.current) return;
    if (next.inventory?.results) {
      inventoryRev.current = next.inventory.revision;
      setInventoryResults(next.inventory.results);
    }
    if (next.rows) {
      const data = next.rows;
      rev.current = next.revision;
      cache.sync(data);
      const done = data.filter((row) => row.status === "ReportedComplete");
      const latest = done.find((row) => row.id === lastActive.current);
      setLast(
        (prev) =>
          latest?.id ??
          (done.some((row) => row.id === prev)
            ? prev
            : (done.at(-1)?.id ?? null)),
      );
      show(data);
      select(
        (prev) =>
          new Set(
            data
              .filter((x) => prev.has(x.id) && x.id !== next.active)
              .map((x) => x.id),
          ),
      );
    }
    lastActive.current = next.active;
    setView(next);
    if (next.results && scanId.current !== next.scan_id) {
      const data = await invoke<Preview[]>("results", { id: next.scan_id });
      if (ticket === tick.current) {
        scanId.current = next.scan_id;
        previewSet(data);
      }
    } else if (!next.results) previewSet((prev) => (prev.length ? [] : prev));
  }
  useEffect(() => {
    refresh();
    invoke<Settings>("preferences")
      .then((saved) => {
        set({ ...saved, diagnostics: false });
        load(true);
      })
      .catch(() => alert(faults.Settings));
    let timer: number;
    let stop = false;
    async function poll() {
      try {
        await update();
      } catch {
        alert(faults.Internal);
      }
      if (!stop) timer = window.setTimeout(poll, 350);
    }
    void poll();
    return () => {
      stop = true;
      clearTimeout(timer);
    };
  }, []);
  async function action(name: string, args: Record<string, unknown> = {}) {
    setBusy(true);
    alert("");
    try {
      await invoke(name, args);
      await update();
    } catch (e) {
      alert(describeFault(e, faults));
    } finally {
      setBusy(false);
    }
  }
  async function checkTitles() {
    setChecking(true);
    alert("");
    try {
      await invoke("check_console", { settings, revision: view?.revision });
      await update();
    } catch (e) {
      alert(describeFault(e, faults));
    } finally {
      setChecking(false);
    }
  }
  async function discover(networkOnly = false) {
    if (locked) return;
    showFound([]);
    message("");
    if (!finder.current?.open) finder.current?.showModal();
    search(true);
    try {
      const results = await invoke<DiscoveryHit[]>("discover_consoles", {
        networkOnly,
        local: settings.local,
        diagnostics: settings.diagnostics,
      });
      showFound(results);
      message(discoveryStatus(results, networkOnly));
    } catch (e) {
      message(
        e === "Cancelled" ? "Discovery cancelled." : describeFault(e, faults),
      );
    } finally {
      search(false);
    }
  }
  function chooseReceiver(hit: FoundReceiver) {
    if (locked) return;
    const patch = {
      ip: hit.ip,
      port: hit.port,
      profile: hit.detection.profile,
    };
    finder.current?.close();
    modal.current?.close();
    change(patch);
    void check({ ...settings, ...patch });
  }
  async function check(target: Settings = settings) {
    test(true);
    alert("");
    disconnect(false);
    try {
      await invoke<Detection>("test_connection", { settings: target });
      await update();
    } catch (e) {
      disconnect(true);
      expand(true);
      alert(
        describeFault(e, faults) +
          " Check the PC interface or use Discover Console.",
      );
    } finally {
      test(false);
    }
  }
  const edit = useRef((op: unknown) => void action("edit", { op }));
  const act = (op: unknown) => void action("edit", { op });
  const start = (confirm: boolean) =>
    void action("start", { revision: view?.revision, settings, confirm });
  const verified = view?.verified;
  const matches =
    verified &&
    verified[0].ip === settings.ip &&
    verified[0].local === settings.local &&
    verified[0].port === settings.port &&
    verified[0].profile === settings.profile;
  const verifiedHere = !!(
    ready &&
    matches &&
    !testing &&
    !searching &&
    !disconnected
  );
  const detected = verifiedHere ? view?.detection : null;
  const unavailable =
    disconnected ||
    view?.inventory?.phase === "Unavailable" ||
    (view?.remembered && loaded && !ready);
  const currentCheck =
    verifiedHere &&
    !active &&
    (view?.inventory?.phase === "Completed" || !!view?.inventory?.automatic);
  const info = useMemo(
    () => consoleRows(rows, currentCheck ? inventoryResults : {}),
    [rows, currentCheck, inventoryResults],
  );
  const filtered = filter !== "All packages";
  const visible = useMemo(
    () => visibleRows(rows, info.indicators, filter),
    [rows, info, filter],
  );
  const picks = visibleSelection(visible, selected, active);
  useEffect(() => {
    if (!rows.length) setFilter("All packages");
    // A receiver reply can hide rows. Only the visible intersection is actionable.
  }, [rows.length]);
  const checkText = consoleSummary(info, view?.inventory, verifiedHere);
  const name = testing
    ? "Testing…"
    : unavailable
      ? "Disconnected"
      : matches && ready
        ? "Verified " +
          new Date(verified[1] * 1000).toLocaleTimeString([], {
            hour: "2-digit",
            minute: "2-digit",
            hour12: false,
          })
        : view?.remembered
          ? "Disconnected"
          : "Untested";
  const stats = view?.summary;
  const hasPending = rows.some(
    (x) => x.status === "Pending" || x.status === "RetryPending",
  );
  const complete =
    !!stats && stats.completed > 0 && stats.completed === stats.total;
  const summary = !active && stats && stats.completed > 0 ? stats : null;
  const avg = summary && average(summary.finished_bytes, summary.finished_ms);
  const issues = rows.filter(
    (x) =>
      x.status === "Failed" ||
      x.status === "Uncertain" ||
      (x.status === "Skipped" && x.fault && x.fault !== "Cancelled"),
  ).length;
  const stateName = phase(
    !!active,
    blocked && status[blocked.status],
    view?.paused,
    complete,
    r?.stage,
  );
  const isPausing = !!active && r?.stage === "Pausing";
  const isPaused = !!active && r?.stage === "Paused";
  const isResuming = !!active && r?.stage === "Resuming";
  const pauseTransition = isPausing || isResuming;
  const pauseUnsupported = r?.pause_supported === false;
  const canPause =
    !!active &&
    r?.task_id != null &&
    !pauseUnsupported &&
    ["Waiting", "Initializing", "Tracking", "Reconnecting"].includes(r.stage);
  const canResume = !!active && r?.task_id != null && isPaused;
  const { latest, warning, completion } = activitySummary(
    view?.entries ?? [],
    stats,
    r?.stage,
    !!blocked,
  );
  const adapter = interfaces.find((a) => a.ip === settings.local);
  const [stage, done, total] = view?.discovery_progress ?? [null, 0, 0];
  const connectionFields = (
    <>
      <div className="fields">
        <label>
          PS4 address
          <input
            value={settings.ip}
            spellCheck={false}
            maxLength={15}
            placeholder="192.168.1.20"
            disabled={locked}
            onChange={(e) => change({ ip: e.target.value.trim() })}
          />
        </label>
        <label>
          Receiver
          <select
            disabled={locked}
            value={settings.profile}
            onChange={(e) =>
              change({
                profile: e.target.value as Settings["profile"],
                port: e.target.value === "Classic" ? 12800 : 12801,
              })
            }
          >
            <option value="Rawblue">rawblue33</option>
            <option value="Classic">Classic</option>
          </select>
        </label>
        <label>
          Port
          <input
            type="number"
            min="1"
            max="65535"
            value={settings.port || ""}
            disabled={locked}
            onChange={(e) => change({ port: Number(e.target.value) })}
          />
        </label>
        <label>
          PC interface
          <select
            disabled={locked}
            value={
              interfaces.some((a) => a.ip === settings.local)
                ? settings.local
                : ""
            }
            onChange={(e) => change({ local: e.target.value })}
          >
            <option value="">Select adapter</option>
            {interfaces.map((a, i) => (
              <option key={i} value={a.ip}>
                {a.ip} · {a.name}
              </option>
            ))}
          </select>
        </label>
        <button
          disabled={locked}
          aria-label="Refresh adapters"
          onClick={() => {
            refresh();
          }}
        >
          <Icon name="refresh" />
        </button>
      </div>
      <div className="line discover">
        <button disabled={locked || !adapter} onClick={() => void discover()}>
          Discover Console
        </button>
        <small>
          {adapter
            ? "Checks this private subnet on ports 12800 and 12801."
            : "Select a PC interface to search."}
        </small>
      </div>
    </>
  );
  const actions = (
    <div className="line actions">
      {" "}
      <button
        disabled={busy || queueLocked || view?.scanning}
        onClick={() => action("choose", { folder: true })}
      >
        <Icon name="folder" />
        Scan folder
      </button>
      <button
        className="accent"
        disabled={busy || queueLocked || view?.scanning}
        onClick={() => action("choose", { folder: false })}
      >
        <Icon name="plus" />
        Add files
      </button>
    </div>
  );
  const rate =
    active && r?.elapsed_ms && p?.received
      ? (1000 * p.received) / r.elapsed_ms
      : stats?.finished_ms
        ? (1000 * stats.finished_bytes) / stats.finished_ms
        : 0;
  const pct = p?.percent ?? 0;

  return (
    <main>
      <header>
        <img className="logo" src={mark} alt="" />
        <h1>
          PKG <span>Nexus</span>
        </h1>
        <small className="version">v1.2.1</small>
        <span className="spacer" />
        <span className="lan">
          <Icon name="shield" />
          LAN only
        </span>
        <button className="set" onClick={() => modal.current?.showModal()}>
          <Icon name="settings" />
          Settings
        </button>
      </header>
      <dialog ref={modal} className="settings" aria-label="Settings">
        <div className="line">
          <h2>
            <Icon name="settings" />
            Settings
          </h2>
          <span className="spacer" />
          <button
            aria-label="Close settings"
            onClick={() => modal.current?.close()}
          >
            <Icon name="close" />
          </button>
        </div>
        <h3>Console connection</h3>
        {connectionFields}
        <h3>Console intelligence</h3>
        <div className="options">
          <label>
            <input
              type="checkbox"
              disabled={!loaded}
              checked={settings.auto_check}
              onChange={(e) => change({ auto_check: e.target.checked })}
            />
            Automatic Console Check
          </label>
          <small>
            After verification, queue additions and transfers, checks send
            queued title IDs to the selected receiver over the local network. A
            title match cannot confirm an exact version, update or DLC. Results
            stay in memory.
          </small>
        </div>
        <h3>Queue</h3>
        <div className="options">
          <label title="Checks transfer completion before sending the next package. Verify installation on the console.">
            <input
              type="checkbox"
              disabled={locked}
              checked={settings.automatic}
              onChange={(e) => change({ automatic: e.target.checked })}
            />
            Auto advance
          </label>

          <small>
            Off by default. Verify each transfer manually unless you opt in.
            Automatic progression cannot confirm installation.
          </small>
          <label title="Include subfolders in scans and folder drops">
            <input
              type="checkbox"
              disabled={!loaded || view?.scanning}
              checked={settings.recursive}
              onChange={(e) => change({ recursive: e.target.checked })}
            />
            Include subfolders when scanning
          </label>
        </div>
        <h3>Notifications</h3>
        <label>
          <input
            type="checkbox"
            disabled={locked}
            checked={settings.notify}
            onChange={(e) => change({ notify: e.target.checked })}
          />
          Notify on finish
        </label>

        <h3>Diagnostics</h3>
        <div className="options">
          <label
            className="protocol"
            title="Write sanitized discovery, RPI and package request details to %LOCALAPPDATA%\local.pkgnexus.desktop\protocol.log"
          >
            <input
              type="checkbox"
              checked={settings.diagnostics}
              disabled={locked || !view?.protocol_available}
              onChange={(e) => change({ diagnostics: e.target.checked })}
            />
            {view && !view.protocol_available
              ? "Protocol log unavailable"
              : "Protocol log"}
          </label>
          <small>
            Session only. Logs include aggregate discovery results, sanitized
            transfer events and request counts.
          </small>
        </div>
        <div className="line bottom">
          <button onClick={() => action("show_logs")}>
            <Icon name="folder" />
            Open log folder
          </button>
          <span className="spacer" />
          <button className="primary" onClick={() => modal.current?.close()}>
            Done
          </button>
        </div>
      </dialog>
      <dialog
        ref={finder}
        className="finder"
        aria-label="Discover Console"
        onCancel={(e) => {
          if (searching) {
            e.preventDefault();
            void invoke("cancel_discovery");
          }
        }}
      >
        <h2>
          <Icon name="console" />
          Discover Console
        </h2>
        <p>
          {adapter?.name} · {settings.local}
        </p>
        <div role="status">
          {searching
            ? stage === "Network"
              ? "Searching the local network · " + done + " / " + total
              : stage === "Verify"
                ? "Verifying detected receivers · " + done + " / " + total
                : stage === "Native"
                  ? "Searching for PlayStation consoles…"
                  : "Preparing discovery…"
            : discoveryMessage}
        </div>
        {searching && (
          <progress max={total || 1} value={total ? done : undefined} />
        )}
        {found.length > 0 && (
          <>
            <p>
              <small>
                Receiver details are self-reported. Confirm the address on your
                PS4.
              </small>
            </p>
            <div className="results">
              {found.map(({ ip, console: device, receivers }) => (
                <section
                  className="console-hit"
                  key={ip + ":" + receivers[0]?.port}
                >
                  <strong>{ip}</strong>
                  {device ? (
                    <>
                      <small>
                        PS4 · Native DDP · {device.availability}
                        {device.hostname && (
                          <>
                            {" "}
                            · <bdi>{device.hostname}</bdi>
                          </>
                        )}
                      </small>
                      <span>
                        {device.app || device.title ? (
                          <>
                            Running · <bdi>{device.app || device.title}</bdi>
                          </>
                        ) : (
                          "No running application reported"
                        )}
                      </span>
                    </>
                  ) : (
                    <small>
                      TCP network search · Console details unavailable
                    </small>
                  )}
                  {!receivers.length && (
                    <span className="warn">
                      Receiver unverified.{" "}
                      {device?.availability === "Standby"
                        ? "Check the console and search again."
                        : "Launch Remote Package Installer and search again."}
                    </span>
                  )}
                  {receivers.map((hit) => (
                    <button
                      key={hit.port}
                      disabled={locked}
                      onClick={() => chooseReceiver(hit)}
                    >
                      <strong>
                        {hit.ip}:{hit.port}
                      </strong>
                      <span>
                        {hit.detection.profile === "Rawblue"
                          ? "rawblue33"
                          : "Classic"}{" "}
                        compatible ·{" "}
                        {hit.detection.version
                          ? "v" + hit.detection.version
                          : "Version unknown"}
                      </span>
                      <span className="spacer" />
                      <span className="ok">Select</span>
                    </button>
                  ))}
                </section>
              ))}
            </div>
          </>
        )}
        <div className="line bottom">
          <span className="spacer" />
          {searching ? (
            <button onClick={() => void invoke("cancel_discovery")}>
              Cancel discovery
            </button>
          ) : (
            <>
              {found.some((h) => h.console) && (
                <button
                  disabled={locked}
                  title="Search TCP ports 12800 and 12801 and replace this list"
                  onClick={() => void discover(true)}
                >
                  Search Network
                </button>
              )}
              <button onClick={() => finder.current?.close()}>Close</button>
            </>
          )}
        </div>
      </dialog>
      <section className="connection">
        <div className="line">
          <button
            className="disclose"
            aria-expanded={expanded}
            onClick={() => expand(!expanded)}
          >
            <Icon name="console" />
            Console
            <Icon name="down" />
          </button>
          <span className="address">
            {settings.ip ? settings.ip + ":" + settings.port : "No address set"}
          </span>
          <small>
            {settings.profile === "Rawblue" ? "rawblue33" : "Classic"}
          </small>
          <span className="spacer" />
          <small
            className={verifiedHere ? "ok" : ""}
            title={
              "Last receiver check only" +
              (detected?.version ? " · RPI " + detected.version : "")
            }
          >
            {name}
          </small>
          {ready ? (
            <>
              <button disabled={locked || !ready} onClick={() => void check()}>
                {view?.remembered && !verifiedHere
                  ? "Reconnect"
                  : "Test connection"}
              </button>
            </>
          ) : (
            <button disabled={locked} onClick={() => expand(!expanded)}>
              {expanded ? "Collapse" : "Configure"}
            </button>
          )}
        </div>
        {expanded && connectionFields}
      </section>
      {view?.storage === "Review" && (
        <Recovery format={bytes} refresh={update} />
      )}
      {storageError ? (
        <div role="alert">{storageError}</div>
      ) : (
        error && (
          <div role="alert">
            {error}
            <button onClick={() => alert("")}>Dismiss</button>
          </div>
        )
      )}

      <section className={"queue " + (view?.dragging ? "drag" : "")}>
        <div className="line tools">
          <h2>
            <Icon name="box" />
            Package queue
          </h2>
          {view?.storage === "Ready" && view.restored && rows.length > 0 && (
            <small className="ok">Restored</small>
          )}
          <span className="count" title="Visible / total packages">
            {visible.length}/{rows.length}
          </span>
          <small>{bytes(rows.reduce((sum, x) => sum + x.meta.size, 0))}</small>
          <span className="spacer" />
          <small className="mode">
            {settings.automatic ? "Auto advance" : "Manual confirmation"}
          </small>
          {(rows.length > 0 || checkingNow) &&
            (checkingNow ? (
              <button onClick={() => void invoke("cancel_console_check")}>
                Cancel check
              </button>
            ) : (
              <button
                disabled={locked || !verifiedHere || !info.total}
                title={checkText}
                onClick={() => void checkTitles()}
              >
                <Icon name={currentCheck ? "refresh" : "console"} />
                {currentCheck ? "Refresh check" : "Check Console"}
              </button>
            ))}
          {rows.length > 0 && actions}
        </div>
        {stats && rows.length > 0 && (
          <div className="overall">
            <b>
              {stats.completed === stats.total && stats.total > 0
                ? "Finished · "
                : ""}
              {stats.completed}/{stats.total} complete
              {stats.skipped ? " · " + stats.skipped + " skipped" : ""}
              {stats.verified
                ? " · " + stats.verified + " verified by you"
                : ""}
            </b>
            <progress
              aria-label="Overall transfer progress"
              max={100}
              value={stats.percent}
            />
            <b>{Math.floor(stats.percent * 10) / 10}%</b>
            <span>{bytes(stats.remaining)} left</span>
            <span>
              {isPaused
                ? "Paused"
                : "Transfer ETA " +
                  duration(
                    rate && stats.remaining && !blocked
                      ? Math.ceil(stats.remaining / rate)
                      : null,
                  )}
            </span>
            {!complete && stats.finished_ms > 0 && (
              <span>
                {speed((1000 * stats.finished_bytes) / stats.finished_ms)} ·{" "}
                {duration(Math.round(stats.finished_ms / 1000))}
              </span>
            )}
          </div>
        )}
        {view?.scanning ? (
          <div className="line scan" role="status">
            Scanning · {c?.visited} checked · {c?.found} PKGs found
            <span className="spacer" />
            <button onClick={() => action("cancel_scan")}>Cancel scan</button>
          </div>
        ) : c &&
          (c.limited ||
            c.skipped ||
            c.cancelled ||
            c.duplicates ||
            (c.visited && !c.found)) ? (
          <small className="scan">
            {c.cancelled
              ? "Scan cancelled"
              : c.found +
                " found · " +
                c.skipped +
                " skipped · " +
                c.duplicates +
                " duplicates"}
            {c.limited ? " · Limit reached. Try a smaller folder." : ""}
          </small>
        ) : null}
        {rows.length ? (
          <LivePercent.Provider value={pct}>
            <List
              filtered={filtered}
              rows={visible}
              indicators={info.indicators}
              checked={currentCheck ? view.inventory.checked : null}
              active={active}
              selected={selected}
              setSelected={select}
              edit={edit.current}
            />
          </LivePercent.Provider>
        ) : view?.storage === "Review" ? (
          <div className="drop">
            <Parcel />
            <small>Transfers wait for you to select Start.</small>
          </div>
        ) : (
          <div className="drop">
            <Parcel />
            <b>Drop PKG files or folders here</b>
            <small>Choose packages or scan a folder to build your queue.</small>
            {actions}
          </div>
        )}
        {rows.length > 0 && (
          <div className="line batch">
            <select
              className="filter"
              aria-label="Filter queue"
              value={filter}
              title="Title filters apply to base games. Base present applies to updates and DLC."
              onChange={(e) => {
                setFilter(e.target.value as Filter);
                select(new Set());
              }}
            >
              {filters.map((option) => (
                <option key={option}>{option}</option>
              ))}
            </select>
            <small className="check-summary" title={checkText} role="status">
              {filtered
                ? (checkingNow || unavailable ? checkText + " · " : "") +
                  visible.length +
                  " of " +
                  rows.length +
                  " visible · Transfers use full queue"
                : checkText}
            </small>
            <div className="spacer" />
            <button
              title="Remove selected visible packages only"
              disabled={!picks.length}
              onClick={() => act({ Remove: picks })}
            >
              Remove {picks.length || "selected"}
            </button>
            <button
              title="Clear completed packages from the full queue"
              disabled={
                filtered ||
                !rows.some(
                  (x) =>
                    x.status === "ReportedComplete" ||
                    x.status === "UserVerified",
                )
              }
              onClick={() => act("ClearCompleted")}
            >
              Clear completed
            </button>
            <button
              title="Remove all packages from the queue"
              disabled={filtered || !!active || !rows.length}
              onClick={() => act("Clear")}
            >
              Clear queue
            </button>
          </div>
        )}
      </section>
      <section className={"transfer " + (active ? "live" : "")}>
        {focus && (
          <div className="backdrop">
            <img alt="" src={hero?.backdrop || mark} />
          </div>
        )}
        <div className="line now">
          {focus ? <Thumb art={hero} /> : <Icon name="activity" />}
          <div className="grow" role="status" title={focus?.meta.name}>
            <small>
              {active
                ? r
                  ? events[r.stage]
                  : "Rechecking file"
                : complete
                  ? "Queue finished"
                  : blocked
                    ? "Queue stopped"
                    : view?.paused
                      ? "Verify on PS4"
                      : summary
                        ? "Transfer reported complete"
                        : "Transfer"}
              {focus && (
                <>
                  {" "}
                  · <Badge art={hero} />
                  {hero?.version && " · v" + hero.version}
                </>
              )}
            </small>
            <strong>
              {current
                ? titleOf(current.meta.name, hero)
                : blocked
                  ? stateName + " · " + titleOf(blocked.meta.name, hero)
                  : complete
                    ? (recent ? titleOf(recent.meta.name, hero) + " · " : "") +
                      "Verify installation on PS4"
                    : view?.paused
                      ? stateName
                      : !rows.length
                        ? "Waiting for packages"
                        : !hasPending
                          ? "No pending transfers"
                          : !ready
                            ? "Configure the console to start"
                            : "Ready to transfer"}
            </strong>
          </div>
          {active ? (
            <>
              {r?.task_id != null && (
                <button
                  disabled={
                    busy ||
                    pauseTransition ||
                    (isPaused ? !canResume : !canPause)
                  }
                  title={
                    pauseUnsupported
                      ? "This receiver does not support pause or resume."
                      : isPaused
                        ? "Resume this task on the console"
                        : "Pause this task on the console"
                  }
                  onClick={() =>
                    action(isPaused ? "resume" : "pause", { id: active })
                  }
                >
                  {isPausing
                    ? "Pausing…"
                    : isResuming
                      ? "Resuming…"
                      : isPaused
                        ? "Resume"
                        : "Pause"}
                </button>
              )}
              <button
                disabled={view?.stopping || pauseTransition}
                onClick={() => action("stop_after")}
              >
                {view?.stopping
                  ? "Stopping after current"
                  : "Stop after current"}
              </button>
              <button
                className="danger"
                onClick={() => action("cancel", { id: active })}
              >
                Cancel transfer
              </button>
            </>
          ) : blocked ? (
            <>
              <button
                disabled={queueLocked}
                onClick={() => act({ Skip: blocked.id })}
              >
                Skip package
              </button>
              <button
                className="accent"
                disabled={queueLocked}
                onClick={() => act({ Retry: blocked.id })}
              >
                Retry package
              </button>
            </>
          ) : view?.paused ? (
            <>
              <button onClick={() => action("stop_after")}>End queue</button>
              <button
                className="primary"
                disabled={busy || queueLocked}
                onClick={() => start(true)}
              >
                Confirm &amp; continue
              </button>
            </>
          ) : (
            <button
              className="primary"
              disabled={locked || queueLocked || !ready || !hasPending}
              onClick={() => start(false)}
            >
              <Icon name="send" />
              Start queue
            </button>
          )}
        </div>
        {blocked && (
          <small className="bad">
            Check the console first. Retry returns this package to the front for
            a new Start.
          </small>
        )}

        {active && (
          <div className="line percent">
            <progress max="100" value={pct} aria-label="Console progress" />
            <b>{(Math.floor(pct * 10) / 10).toFixed(1)}%</b>
          </div>
        )}
        {(!!active || summary) && (
          <div className="metrics">
            <Metric
              label={summary ? "Average speed" : "PC speed · 5s"}
              value={
                isPaused
                  ? "Paused"
                  : summary
                    ? avg
                      ? speed(avg)
                      : "—"
                    : r && Number.isFinite(r.rate)
                      ? speed(r.rate)
                      : "—"
              }
            />
            {active && (
              <Trace key={active} ms={r?.elapsed_ms ?? 0} rate={r?.rate ?? 0} />
            )}
            <Metric
              label="Elapsed"
              value={duration(
                summary
                  ? summary.finished_ms
                    ? Math.floor(summary.finished_ms / 1000)
                    : null
                  : r
                    ? Math.floor(r.elapsed_ms / 1000)
                    : null,
              )}
            />
            {active && (
              <>
                <Metric
                  label="Console received"
                  value={p?.received != null ? bytes(p.received) : "—"}
                />
                <Metric label="PC served" value={r ? bytes(r.served) : "—"} />
                <Metric
                  label="Transfer ETA"
                  value={
                    isPaused
                      ? "Paused"
                      : duration(r?.stage === "Tracking" ? p?.eta : null)
                  }
                />
              </>
            )}
            {summary && (
              <>
                <Metric
                  label="Transferred"
                  value={bytes(summary.finished_bytes)}
                />
                <Metric
                  label="Completed"
                  value={summary.completed + " / " + summary.total}
                />
              </>
            )}
          </div>
        )}
        {!active && issues > 0 && (
          <small className="bad">Failed or uncertain · {issues}</small>
        )}
        {r && r.connections != null && (
          <small className="callback">
            {r.task_id != null && "Task " + r.task_id + " · "}
            {callbackStatus(r.connections, r.requests, r.served, !!active)}
          </small>
        )}
        {active && r?.control_fault != null && (
          <small className="bad" role="status">
            {describeFault(r.control_fault, faults)}
          </small>
        )}
      </section>
      <section className="history">
        <div className="line">
          <button
            className="disclose"
            aria-expanded={logs}
            onClick={() => showLogs(!logs)}
          >
            <Icon name="log" />
            Activity
            <Icon name="down" />
          </button>
          <small className={"grow " + (warning ? "uncertain" : "")}>
            {latest &&
              new Date(latest.time * 1000).toLocaleTimeString() +
                " · " +
                (completion ?? events[latest.event] ?? latest.event) +
                (latest.fault
                  ? " · " + describeFault(latest.fault, faults)
                  : "")}
          </small>
          <small>
            {settings.diagnostics
              ? "PC protocol on"
              : view?.logging
                ? "PC log"
                : "Session only"}
          </small>
        </div>
        {receiverOpen && detected && (
          <ReceiverLogs
            version={detected.version}
            close={() => openReceiver(false)}
          />
        )}
        {logs && (
          <>
            <div className="line">
              <small>PC activity</small>
              <span className="spacer" />
              {detected?.profile === "Rawblue" &&
              detected.capabilities?.receiver_log === "Confirmed" ? (
                <button disabled={locked} onClick={() => openReceiver(true)}>
                  Receiver logs
                </button>
              ) : (
                <small>
                  {settings.profile === "Classic"
                    ? "Receiver logs unavailable on Classic"
                    : "Receiver logs require verified rawblue33 V3.58"}
                </small>
              )}
            </div>
            <div className="entries">
              {view?.entries.map(({ event, time, fault }, i) => (
                <div key={i}>
                  <time>{new Date(time * 1000).toLocaleTimeString()}</time>
                  <span className={fault && fault !== "Cancelled" ? "bad" : ""}>
                    {events[event]}
                    {fault ? " · " + describeFault(fault, faults) : ""}
                  </span>
                </div>
              ))}
            </div>
          </>
        )}
      </section>
      {preview.length > 0 && (
        <Results
          error={error}
          items={preview}
          busy={busy}
          finish={(indices) =>
            void action("include", { id: view?.scan_id, indices })
          }
        />
      )}
    </main>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
