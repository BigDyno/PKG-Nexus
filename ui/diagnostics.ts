export type Fault =
  | string
  | { ConsoleError: number }
  | { RejectedCode: number }
  | { CancelRejected: number };

const advice: Record<number, string> = {
  0x80990004:
    "RPI refused the package. Check the package type, especially license-only content that may require local installation.",
  0x80990015:
    "Duplicate download task. Check Notifications → Downloads for the existing task. If it failed, remove only that failed download entry before retrying. Leave active downloads alone.",
  0x80990019:
    "RPI cannot find the task. It may have finished or been removed. Check Notifications and the installed application before retrying.",
  0x80991404:
    "The console reported HTTP 404. Check the callback summary for a local 404 and check Downloads for a task using an expired URL.",
};

export function describeFault(
  fault: unknown,
  labels: Record<string, string>,
): string {
  if (typeof fault === "string") return labels[fault] ?? labels.Internal;
  if (!fault || typeof fault !== "object") return labels.Internal;
  const [kind, code] = Object.entries(fault)[0] ?? [];
  if (!Number.isInteger(code) || code < 0 || code > 0xffffffff)
    return labels.Internal;
  const reason =
    kind === "ConsoleError"
      ? "Console task error"
      : kind === "RejectedCode"
        ? "RPI request rejected"
        : kind === "CancelRejected"
          ? "RPI rejected the stop request"
          : null;
  if (!reason) return labels.Internal;
  const hex = "0x" + code.toString(16).toUpperCase().padStart(8, "0");
  const signed = code | 0;
  const decimal =
    signed === code ? String(code) : signed + " signed, " + code + " unsigned";
  const hint =
    advice[code] ??
    "Check the PS4 task details and compare the code with the package request log.";
  return reason + " " + hex + " (" + decimal + "). " + hint;
}

export function callbackStatus(
  connections: number | null,
  requests: number,
  served: number,
  active: boolean,
): string {
  if (connections == null) return "";
  if (connections === 0)
    return active
      ? "Waiting for the console to connect to the package server."
      : "No console connection reached the package server. Check the selected interface, LAN isolation and private firewall policy.";
  if (requests === 0)
    return "Console connected to the package server without a parsed HTTP request.";
  return (
    requests +
    " package request" +
    (requests === 1 ? "" : "s") +
    " from the console." +
    (served === 0 ? " No package body bytes served." : "")
  );
}
