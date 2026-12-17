import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./recovery.css";

type Row = {
  id: number;
  name: string;
  size: string;
  status: string;
  pending: boolean;
  settled: boolean;
  source: string;
  selected: string | null;
  task: number | null;
  destination: string | null;
  evidence: string;
  fault: string | Record<string, number> | null;
};
type Details = {
  revision: number;
  primary: string;
  backup: string;
  repair: boolean;
  protected: boolean;
  rows: Row[];
  total: string;
};
const sourceText: Record<string, string> = {
  Unchecked: "Not checked",
  Ready: "Source verified",
  Moved: "Moved · verified",
  Changed: "Changed · confirm replacement",
  Mismatch: "Different or invalid package",
  Missing: "Missing from folder",
  Inaccessible: "Cannot access source",
};
const labels: Record<string, string> = {
  ReportedComplete: "Reported complete",
  UserVerified: "User verified",
  RetryPending: "Retry pending",
};
function initial(r: Row) {
  return r.settled ? "Keep" : r.pending ? "Queue" : "";
}
function faultText(r: Row) {
  if (!r.fault) return "";
  if (typeof r.fault === "string") return " · " + r.fault;
  return (
    " · 0x" +
    Object.values(r.fault)[0].toString(16).toUpperCase().padStart(8, "0")
  );
}
export function Recovery({
  format,
  refresh,
}: {
  format: (n: number) => string;
  refresh: () => Promise<void>;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [review, setReview] = useState<Details>();
  const [backup, setBackup] = useState(false);
  const [choices, setChoices] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function request(work: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await work();
    } catch (e) {
      if (e !== "Cancelled")
        setError(
          e === "Changed" || e === "FileAccess"
            ? "Source changed or unavailable. Locate it again before restoring."
            : e === "NoPackage"
              ? "No matching rows. Locate a package individually."
              : "Recovery could not finish. Check storage and review the saved files.",
        );
    } finally {
      setBusy(false);
    }
  }
  function load(which: boolean) {
    void request(async () => {
      const data = await invoke<Details>("review_queue", { backup: which });
      setReview(data);
      setBackup(which);
    });
  }
  useEffect(() => {
    load(false);
  }, []);
  if (!review)
    return <div role="status">{error || "Checking saved queue…"}</div>;
  const data = review;
  const key = (r: Row) => String(backup) + "-" + r.id;
  const choice = (r: Row) => choices[key(r)] ?? initial(r);
  const unresolved = data.rows.filter(
    (r) =>
      !choice(r) || (["Queue", "Retry"].includes(choice(r)) && !r.selected),
  ).length;
  function locate(id: number | null) {
    void request(async () =>
      setReview(
        await invoke<Details>("authorize_source", {
          id,
          revision: data.revision,
          backup,
        }),
      ),
    );
  }
  function resolve(discard: boolean) {
    void request(async () => {
      await invoke("resolve_queue", {
        decision: {
          discard,
          backup,
          revision: data.revision,
          choices: discard ? [] : data.rows.map((r) => [r.id, choice(r)]),
        },
      });
      dialog.current?.close();
      await refresh();
    });
  }
  const count =
    data.rows.length +
    " package" +
    (data.rows.length === 1 ? "" : "s") +
    " · " +
    format(Number(data.total));
  const heading = data.protected
    ? "Saved queue protected"
    : data.repair
      ? "Queue storage needs review"
      : "Saved queue";
  return (
    <>
      <div className="line recovery-banner" role="status">
        <strong>{heading}</strong>
        <span>{count}</span>
        <span className="spacer" />
        <small>Transfers blocked</small>
        <button className="accent" onClick={() => dialog.current?.showModal()}>
          Review queue
        </button>
      </div>
      <dialog
        className="recovery"
        ref={dialog}
        aria-label="Review saved queue"
        onCancel={(e) => {
          if (busy) e.preventDefault();
        }}
      >
        <div className="line">
          <h2>Review saved queue</h2>
          <span className="spacer" />
          <button disabled={busy} onClick={() => dialog.current?.close()}>
            Close
          </button>
        </div>
        <div className="slots">
          {[false, true].map((b) => (
            <button
              key={String(b)}
              aria-pressed={b === backup}
              disabled={busy}
              onClick={() => load(b)}
            >
              {b ? "Backup" : "Primary"}
              <small>{b ? data.backup : data.primary}</small>
            </button>
          ))}
        </div>
        <p
          className={data.protected || data.repair || backup ? "uncertain" : ""}
        >
          {data.protected
            ? "Read only. An unsupported version or storage limit prevents changes. Preserve both files for review."
            : backup
              ? "The backup may predate a transfer or a queue clear. Check console Downloads before authorizing any retry."
              : data.repair
                ? "Storage is damaged or inconsistent. Recovery archives both available files locally. Check console Downloads before retrying."
                : "Choose a folder to check matching files, or locate packages individually. Check previous tasks on the console. Restoring never starts a transfer."}
        </p>
        <div className="line">
          <strong>{count}</strong>
          <span className="spacer" />
          {!data.protected &&
            data.rows.some((r) => !r.settled && !r.selected) && (
              <button disabled={busy} onClick={() => locate(null)}>
                Authorize folder
              </button>
            )}
        </div>
        <div className="history-list">
          {!data.rows.length && <p>No readable packages in this file.</p>}
          {data.rows.map((r) => (
            <div className="history-row" key={key(r)}>
              <div>
                <strong title={r.name}>{r.name}</strong>
                <small>
                  {format(Number(r.size))} · {labels[r.status] ?? r.status}
                </small>
                <small
                  className={
                    r.settled ? "ok" : r.pending && !backup ? "" : "uncertain"
                  }
                >
                  {r.evidence}
                  {r.task !== null ? " · Task " + r.task : ""}
                  {faultText(r)}
                </small>
                {r.destination && (
                  <small>Previous console · {r.destination}</small>
                )}
              </div>
              <div>
                <small
                  className={
                    r.source === "Changed"
                      ? "uncertain"
                      : r.selected
                        ? "ok"
                        : r.source === "Unchecked"
                          ? ""
                          : "bad"
                  }
                >
                  {sourceText[r.source]}
                </small>
                {r.selected && r.selected !== r.name && (
                  <small title={r.selected}>{r.selected}</small>
                )}
                {!data.protected && choice(r) !== "Keep" && (
                  <button disabled={busy} onClick={() => locate(r.id)}>
                    Locate file
                  </button>
                )}
              </div>
              <select
                aria-label={"Decision for " + r.name}
                value={choice(r)}
                disabled={busy || data.protected}
                onChange={(e) =>
                  setChoices({ ...choices, [key(r)]: e.target.value })
                }
              >
                {!r.pending && !r.settled && (
                  <option value="">Choose outcome</option>
                )}
                {r.pending && <option value="Queue">Restore pending</option>}
                {r.settled && <option value="Keep">Keep history</option>}
                {!r.pending && <option value="Retry">Retry as new</option>}
                {!r.pending && <option value="Verify">Verified by me</option>}
                <option value="Skip">Skip package</option>
                <option value="Remove">Remove package</option>
              </select>
            </div>
          ))}
        </div>
        {error && (
          <p className="bad" role="alert">
            {error}
          </p>
        )}
        {!data.protected && (
          <div className="line">
            <button
              disabled={busy}
              className="danger"
              onClick={() => resolve(true)}
            >
              Discard saved queue
            </button>
            <span className="spacer" />
            <small role="status">
              {busy
                ? "Working…"
                : unresolved
                  ? unresolved + " need review"
                  : data.rows.length
                    ? "Ready for review"
                    : ""}
            </small>
            <button
              className="primary"
              disabled={busy || !!unresolved || !data.rows.length}
              onClick={() => resolve(false)}
            >
              {backup
                ? "Restore reviewed backup"
                : data.repair
                  ? "Repair and restore"
                  : "Restore reviewed queue"}
            </button>
          </div>
        )}
      </dialog>
    </>
  );
}
