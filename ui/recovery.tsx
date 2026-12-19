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
  remaining: { count: number; bytes: string; ready: boolean } | null;
  revision: number;
  primary: string;
  backup: string;
  repair: boolean;
  conflict: boolean;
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
function initial(r: Row) {
  return r.settled ? "Keep" : r.pending ? "Queue" : "";
}
function faultText(r: Row) {
  if (!r.fault) return "";
  if (typeof r.fault === "string") return r.fault;
  return (
    "0x" + Object.values(r.fault)[0].toString(16).toUpperCase().padStart(8, "0")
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
  const [technical, setTechnical] = useState(false);
  const [detailed, setDetailed] = useState(false);
  const [error, setError] = useState("");
  async function request(work: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await work();
    } catch (e) {
      if (e !== "Cancelled") {
        setDetailed(true);
        if (!dialog.current?.open) dialog.current?.showModal();
        setError(
          e === "Changed" || e === "FileAccess"
            ? "Source changed or unavailable. Locate it again before restoring."
            : e === "NoPackage"
              ? "No matching rows. Locate a package individually."
              : "Recovery could not finish. Check storage and review the saved files.",
        );
      }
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
  function locate(id: number | null, quick = false) {
    void request(async () => {
      const result = await invoke<Details>("authorize_source", {
        id,
        revision: data.revision,
        backup,
      });
      if (result.revision === data.revision) return; // Picker cancelled.
      setReview(result);
      if (!quick) return;
      if (result.remaining?.ready) {
        await resolve(false, result);
      } else {
        setDetailed(true);
        dialog.current?.showModal();
      }
    });
  }
  async function resolve(discard: boolean, snapshot = data) {
    await invoke("resolve_queue", {
      decision: {
        discard,
        backup,
        revision: snapshot.revision,
        choices: discard ? [] : snapshot.rows.map((r) => [r.id, choice(r)]),
      },
    });
    dialog.current?.close();
    await refresh();
  }
  const count =
    data.rows.length +
    " package" +
    (data.rows.length === 1 ? "" : "s") +
    " · " +
    format(Number(data.total));
  const remaining = !detailed && data.remaining;
  const showSlots = data.repair || data.conflict;
  const heading = data.protected
    ? "Saved queue protected"
    : data.repair
      ? "Saved queue needs repair"
      : "Previous queue needs review";
  const slots = (
    <div className="slots">
      {[false, true].map((b) => (
        <button
          key={String(b)}
          aria-pressed={b === backup}
          disabled={busy}
          onClick={() => load(b)}
        >
          {b ? "Backup" : "Primary"}
          <small>
            {!technical &&
            (b ? data.backup : data.primary).startsWith("Generation ")
              ? "Available"
              : b
                ? data.backup
                : data.primary}
          </small>
        </button>
      ))}
    </div>
  );
  return (
    <>
      <div className="line recovery-banner" role="status">
        {remaining ? (
          <>
            <strong>Previous queue found</strong>
            <span>
              {remaining.count} package{remaining.count === 1 ? "" : "s"}{" "}
              remaining · {format(Number(remaining.bytes))}
            </span>
            <span className="spacer" />
            <button
              className="accent"
              disabled={busy}
              onClick={() => locate(null, true)}
            >
              {busy ? "Working…" : "Restore queue"}
            </button>
            <button
              disabled={busy}
              onClick={() => request(() => resolve(true))}
            >
              Discard
            </button>
          </>
        ) : (
          <>
            <strong>{heading}</strong>
            <span className="spacer" />
            <button
              className="accent"
              disabled={busy}
              onClick={() => dialog.current?.showModal()}
            >
              Review queue
            </button>
          </>
        )}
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
        {showSlots && slots}
        <details onToggle={(e) => setTechnical(e.currentTarget.open)}>
          <summary>Technical details</summary>
          {!showSlots && slots}
        </details>
        <p className={data.protected || showSlots || backup ? "uncertain" : ""}>
          {data.protected
            ? "Read only. An unsupported version or storage limit prevents changes. Preserve both files for review."
            : backup
              ? "The backup may predate a transfer or a queue clear. Check console Downloads before authorizing any retry."
              : data.repair
                ? "Storage is damaged or inconsistent. Recovery archives both available files locally. Check console Downloads before retrying."
                : data.conflict
                  ? "These files disagree. Compare the backup and check Downloads on your console."
                  : data.rows.some((r) => !r.pending && !r.settled)
                    ? "Check Downloads on your console before choosing an action."
                    : "Locate the remaining packages or skip the ones you no longer need."}
        </p>
        <div className="line">
          <strong>{count}</strong>
          <span className="spacer" />
          {!data.protected &&
            data.rows.some((r) => !r.settled && !r.selected) && (
              <button disabled={busy} onClick={() => locate(null)}>
                Locate packages
              </button>
            )}
        </div>
        <div className="history-list">
          {!data.rows.length && <p>No readable packages in this file.</p>}
          {data.rows.map((r) => (
            <div className="history-row" key={key(r)}>
              <div>
                <strong title={r.name}>{r.name}</strong>
                <small>{format(Number(r.size))}</small>
                <small
                  className={
                    r.settled ? "ok" : r.pending && !backup ? "" : "uncertain"
                  }
                >
                  {r.pending ? "Pending" : r.evidence}
                </small>
                {technical && (
                  <>
                    <small>
                      {r.status === "UserVerified"
                        ? "Verified by you"
                        : r.status}
                      {r.task !== null ? " · Task " + r.task : ""}
                      {r.fault && " · " + faultText(r)}
                    </small>
                    {r.destination && (
                      <small>Previous console · {r.destination}</small>
                    )}
                  </>
                )}
              </div>
              <div>
                {choice(r) !== "Keep" && (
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
                )}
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
                  <option value="">Select action</option>
                )}
                {r.pending && <option value="Queue">Restore pending</option>}
                {r.settled && <option value="Keep">Keep history</option>}
                {!r.pending && <option value="Retry">Restart transfer</option>}
                {!r.pending && <option value="Verify">Verified by you</option>}
                <option value="Skip">Skip package</option>
                <option value="Remove">Remove package</option>
              </select>
            </div>
          ))}
        </div>
        {!data.protected &&
          data.rows.some(
            (r) => (!r.pending && !r.settled) || choice(r) === "Retry",
          ) && (
            <p>
              Restarted transfers begin from the start of the file and wait for
              you to select Start.
            </p>
          )}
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
              onClick={() => request(() => resolve(true))}
            >
              Discard saved queue
            </button>
            <span className="spacer" />
            <small role="status">
              {busy
                ? "Working…"
                : unresolved
                  ? unresolved +
                    (unresolved === 1 ? " needs review" : " need review")
                  : ""}
            </small>
            <button
              className="primary"
              disabled={busy || !!unresolved || !data.rows.length}
              onClick={() => request(() => resolve(false))}
            >
              {backup
                ? "Restore backup"
                : data.repair
                  ? "Repair and restore"
                  : "Restore queue"}
            </button>
          </div>
        )}
      </dialog>
    </>
  );
}
