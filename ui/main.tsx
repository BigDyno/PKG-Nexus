import { useState, useEffect } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import "./style.css";
import { type Fault, describeFault, callbackStatus } from "./diagnostics";

type Adapter = { ip: string; name: string };
type Settings = {
  local: string;
  ip: string;
  port: number;
  profile: "Rawblue" | "Classic";
  diagnostics: boolean;
};
type Detection = { profile: Settings["profile"]; version: string | null };
type Progress = {
  percent: number;
  eta: number | null;
  received: number | null;
};
type Report = {
  stage: string;
  fault: Fault | null;
  task_id: number | null;
  connections: number | null;
  requests: number;
  served: number;
  rate: number;
  progress: Progress | null;
};
type View = {
  package: { name: string; content_id: string; size: number } | null;
  selection: number;
  choosing: boolean;
  active: boolean;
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
  FileType: "Choose one local or network .pkg file.",
  FileAccess: "Cannot read this package. Check access and the network share.",
  Header:
    "Invalid header, content ID or size. Choose a complete, single PS4 package.",
  Bind: "Cannot serve on this interface. Check that the adapter is still connected.",
  Network: "Cannot reach the console. Check RPI, the address and the port.",
  Timeout: "RPI timed out. Check the console and LAN connection.",
  Protocol: "Unexpected RPI reply. Check the port and receiver profile.",
  Rejected: "RPI declined the request. Check the console for details.",
  UnknownSubmission:
    "RPI did not confirm a task ID. Check the console before retrying.",
  ProgressUnavailable:
    "RPI progress unavailable. Check the console. The package remains available.",
  Expired: "The sharing window expired. Check the console before retrying.",
  Busy: "Wait for the current operation to finish.",
  NoPackage: "The selection changed. Check the package before installing.",
  CancelUnconfirmed:
    "Sharing stopped. Check the console because RPI did not confirm cancellation.",
  Cancelled: "The transfer was cancelled.",
  Internal: "The operation failed. Restart PKG Nexus and try again.",
};
const events: Record<string, string> = {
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
  Tracking: "Receiving console progress",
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
  console:
    "M4 4h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2M8 21h8M12 18v3",
  box: "M12 2l9 5v10l-9 5-9-5V7z M3 7l9 5 9-5M12 12v10M7.5 4.5l9 5",
  activity: "M2 12h5l3-9 4 18 3-9h5",
  log: "M4 5h16M4 12h16M4 19h10",
  shield: "M12 2l8 3v6c0 5-4 9-8 11-4-2-8-6-8-11V5z M8.5 11.5l2.5 2.5 5-5",
  refresh: "M3 11a9 9 0 0 1 15-6l3 3m0-6v6h-6m6 5a9 9 0 0 1-15 6l-3-3m0 6v-6h6",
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

function App() {
  const [interfaces, setInterfaces] = useState<Adapter[]>([]);
  const [settings, setSettings] = useState<Settings>({
    local: "",
    ip: "",
    port: 12801,
    profile: "Rawblue",
    diagnostics: false,
  });
  const [detected, detect] = useState<Detection | null>(null);
  const [testing, test] = useState(false);
  const [failed, fail] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, alert] = useState("");
  const [view, setView] = useState<View | null>(null);
  const r = view?.report,
    p = view?.package,
    progress = r?.progress;
  const locked = !!view?.active || testing || busy;
  const ready =
    !!settings.ip &&
    !!settings.local &&
    Number.isInteger(settings.port) &&
    settings.port >= 1 &&
    settings.port <= 65535;
  function change(patch: Partial<Settings>) {
    setSettings((prev) => ({ ...prev, ...patch }));
    detect(null);
    fail(false);
    alert("");
  }
  function refresh() {
    change({ local: "" });
    invoke<Adapter[]>("adapters")
      .then(setInterfaces)
      .catch(() => alert(faults.Interface));
  }
  useEffect(() => {
    refresh();
    let closing = false;
    let timer: number;
    async function update() {
      try {
        const state = await invoke<View>("snapshot");
        if (!closing) setView(state);
      } catch {
        alert(faults.Internal);
      }
      if (!closing) timer = window.setTimeout(update, 400);
    }
    void update();
    return () => {
      closing = true;
      clearTimeout(timer);
    };
  }, []);
  async function check() {
    test(true);
    detect(null);
    fail(false);
    alert("");
    try {
      detect(await invoke<Detection>("test_connection", { settings }));
    } catch (e) {
      fail(true);
      alert(describeFault(e, faults));
    } finally {
      test(false);
    }
  }
  async function action(command: string) {
    setBusy(true);
    alert("");
    try {
      await invoke(
        command,
        command === "install" ? { settings, selection: view?.selection } : {},
      );
      setView(await invoke<View>("snapshot"));
    } catch (e) {
      alert(describeFault(e, faults));
    } finally {
      setBusy(false);
    }
  }
  const connection = testing
    ? "Testing…"
    : r?.stage === "Reconnecting"
      ? "Retrying"
      : failed
        ? "Failed"
        : detected
          ? detected.version
            ? "RPI " + detected.version
            : "RPI verified"
          : "Untested";
  const message =
    error ||
    (view?.entries[0]?.event === "SelectionFailed"
      ? describeFault(view.entries[0].fault, faults)
      : null) ||
    (r?.fault && r.fault !== "Cancelled" ? describeFault(r.fault, faults) : "");
  return (
    <main>
      <header>
        <span className="logo">N</span>
        <h1>
          PKG <span>Nexus</span>
        </h1>
        <small>v0.1.2</small>
        <div className="spacer" />
        <div className="lan">
          <Icon name="shield" /> LAN only
        </div>
      </header>
      <div className="grid">
        <section className="connection">
          <h2>
            <Icon name="console" />
            Console
            <span className="spacer" />
            <span
              className={
                "badge " +
                (failed
                  ? "bad"
                  : r?.stage === "Reconnecting"
                    ? ""
                    : detected
                      ? "good"
                      : "")
              }
            >
              {connection}
            </span>
          </h2>
          <fieldset disabled={locked}>
            <label htmlFor="adapter">PC network interface</label>
            <div className="row">
              <select
                id="adapter"
                value={settings.local}
                onChange={(e) => change({ local: e.target.value })}
              >
                <option value="">
                  {interfaces.length
                    ? "Select interface"
                    : "No private IPv4 interface"}
                </option>
                {interfaces.map((a) => (
                  <option key={a.ip} value={a.ip}>
                    {a.ip} · {a.name}
                  </option>
                ))}
              </select>
              <button
                className="square"
                title="Refresh network interfaces"
                aria-label="Refresh network interfaces"
                onClick={refresh}
              >
                <Icon name="refresh" />
              </button>
            </div>
            <label>
              Receiver profile
              <select
                value={settings.profile}
                onChange={(e) => {
                  const raw = e.target.value === "Rawblue";
                  change({
                    profile: raw ? "Rawblue" : "Classic",
                    port: raw ? 12801 : 12800,
                  });
                }}
              >
                <option value="Rawblue">rawblue33 RPI</option>
                <option value="Classic">Classic RPI (flatZ)</option>
              </select>
            </label>
            <div className="address">
              <label>
                PS4 IPv4 address
                <input
                  value={settings.ip}
                  placeholder="192.168.1.20"
                  maxLength={15}
                  spellCheck={false}
                  onChange={(e) => change({ ip: e.target.value.trim() })}
                />
              </label>
              <label>
                RPI port
                <input
                  type="number"
                  min={1}
                  max={65535}
                  value={settings.port || ""}
                  onChange={(e) => change({ port: Number(e.target.value) })}
                />
              </label>
            </div>
            <button className="check" disabled={!ready} onClick={check}>
              {testing ? "Testing…" : "Test connection"}
            </button>
          </fieldset>
        </section>
        <section className="package">
          <h2>
            <Icon name="box" />
            Package
          </h2>
          <button
            className={"drop " + (view?.dragging && !locked ? "over" : "")}
            disabled={locked || view?.choosing}
            onClick={() => action("choose")}
          >
            <Icon name="box" />
            {view?.choosing ? (
              <strong>Selecting package…</strong>
            ) : p ? (
              <>
                <strong title={p.name}>{p.name}</strong>
                <code>{p.content_id}</code>
                <span>{bytes(p.size)} · Header validated</span>
              </>
            ) : (
              <>
                <strong>Drop a .pkg file here</strong>
                <span>Choose one file from this PC or a network share</span>
              </>
            )}
            <span className="browse">
              {p ? "Change package" : "Browse files"}
            </span>
          </button>
          {p && (
            <button
              className="clear"
              disabled={locked || view?.choosing}
              onClick={() => action("clear_package")}
            >
              Clear
            </button>
          )}
        </section>
      </div>
      <section>
        <h2>
          <Icon name="activity" />
          Installation
          <span className="spacer" />
          {view?.active ? (
            <button
              className="danger"
              disabled={busy || r?.stage === "Stopping"}
              onClick={() => action("cancel")}
            >
              Cancel transfer
            </button>
          ) : (
            <button
              className="primary"
              disabled={locked || !p || !detected || view?.choosing}
              onClick={() => action("install")}
            >
              <Icon name="send" />
              Install on PS4
            </button>
          )}
        </h2>
        <div className="line" aria-live="polite">
          {r
            ? events[r.stage]
            : !detected
              ? "Test the console connection to begin"
              : !p
                ? "Select a package to continue"
                : "Ready to install"}
          <b>{progress ? progress.percent.toFixed(1) + "%" : "—"}</b>
        </div>
        <progress
          aria-label="Last console progress"
          max="100"
          value={progress?.percent ?? 0}
        />
        <div className="metrics">
          <div>
            PC bytes served<b>{r ? bytes(r.served) : "—"}</b>
          </div>
          <div>
            Throughput<b>{r ? bytes(r.rate) + "/s" : "—"}</b>
          </div>
          <div>
            Console received
            <b>{progress?.received != null ? bytes(progress.received) : "—"}</b>
          </div>
          <div>
            Console ETA
            <b>
              {duration(
                view?.active && r?.stage === "Tracking" ? progress?.eta : null,
              )}
            </b>
          </div>
        </div>
        {r && r.connections != null && (
          <div className="callback">
            {r.task_id != null && "Task " + r.task_id + " · "}
            {callbackStatus(
              r.connections,
              r.requests,
              r.served,
              !!view?.active,
            )}
          </div>
        )}
        {message && <div role="alert">{message}</div>}
      </section>
      <section className="history">
        <h2>
          <Icon name="log" />
          Activity
          <span className="spacer" />
          <label
            className="protocol"
            title="Write sanitized RPI and package request details to %LOCALAPPDATA%\local.pkgnexus.desktop\protocol.log"
          >
            <input
              type="checkbox"
              checked={settings.diagnostics}
              disabled={locked || !view?.protocol_available}
              onChange={(e) =>
                setSettings({ ...settings, diagnostics: e.target.checked })
              }
            />
            {view && !view.protocol_available
              ? "Protocol log unavailable"
              : "Protocol log"}
          </label>
          <small>
            {view
              ? view.logging
                ? "Local diagnostics on"
                : "Session log only"
              : ""}
          </small>
        </h2>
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
      </section>
    </main>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
