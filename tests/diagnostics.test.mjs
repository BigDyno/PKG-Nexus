import { test } from "node:test";
import assert from "node:assert/strict";
import {
  activitySummary,
  describeFault,
  callbackStatus,
} from "../ui/diagnostics.ts";
const labels = { Internal: "internal", Protocol: "unexpected" };
test("Display the same 32-bit code in each representation", () => {
  const text = describeFault({ ConsoleError: 2157515780 }, labels);
  for (const part of ["0x80991404", "-2137451516", "2157515780", "404"])
    assert.ok(text.includes(part));
  assert.match(describeFault({ ConsoleError: 7 }, labels), /0x00000007/);
  assert.equal(describeFault("Protocol", labels), "unexpected");
});
test("Unknown tasks and rejected stops never assert completion", () => {
  assert.match(
    describeFault({ RejectedCode: 0x80990019 }, labels),
    /may have finished/,
  );
  assert.match(
    describeFault({ CancelRejected: 0x80990019 }, labels),
    /rejected the stop/,
  );
  const duplicate = describeFault({ RejectedCode: 0x80990015 }, labels);
  assert.match(duplicate, /Duplicate download task/);
  assert.match(duplicate, /Notifications → Downloads/);
  assert.match(duplicate, /only that failed download entry/);
  assert.match(
    describeFault({ ConsoleError: 0x80990004 }, labels),
    /package type/,
  );
});
test("A TCP connection, HTTP request and body transfer are distinct", () => {
  assert.equal(callbackStatus(null, 0, 0, false), "");
  assert.match(callbackStatus(0, 0, 0, false), /No console connection/);
  assert.match(callbackStatus(1, 0, 0, true), /without a parsed HTTP request/);
  assert.match(callbackStatus(1, 1, 0, false), /No package body/);
  assert.doesNotMatch(callbackStatus(2, 2, 10, false), /No package body/);
});
test("Recovered polls stay in history without displacing current status or queue completion", () => {
  const entry = (event, fault = null) => ({ event, fault, time: 1 });
  const history = [entry("Reconnecting", "Protocol"), entry("Waiting")];
  const stats = { completed: 2, total: 2, skipped: 0 };
  for (const stage of ["Tracking", "Draining", "ReportedComplete"]) {
    const result = activitySummary([entry(stage), ...history], stats, stage);
    assert.equal(result.latest.event, stage);
    assert.equal(result.warning, false);
    assert.equal(
      result.completion,
      stage === "ReportedComplete"
        ? "Queue completed · 2/2 transferred. Verify installation on PS4."
        : undefined,
    );
  }
  assert.equal(history[0].fault, "Protocol");
  assert.equal(
    activitySummary(
      [entry("ReportedComplete")],
      { ...stats, completed: 1 },
      "ReportedComplete",
    ).completion,
    undefined,
  );
});
test("Initialization is informational while unresolved retries and failures remain prominent", () => {
  const entry = (event, fault = null) => ({ event, fault, time: 1 });
  assert.equal(
    activitySummary([entry("Initializing")], undefined, "Initializing").warning,
    false,
  );
  for (const stage of ["Failed", "Reconnecting"]) {
    const result = activitySummary(
      [entry("QueueUpdated"), entry(stage, "Protocol")],
      undefined,
      stage,
      stage === "Failed",
    );
    assert.equal(result.latest.event, stage);
    assert.equal(result.warning, true);
    assert.equal(result.completion, undefined);
  }
  assert.equal(
    activitySummary(
      [entry("ConnectionFailed", "Network"), entry("ReportedComplete")],
      undefined,
      "ReportedComplete",
    ).warning,
    true,
  );
});
