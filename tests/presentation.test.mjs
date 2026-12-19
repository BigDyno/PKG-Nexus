import { test } from "node:test";
import assert from "node:assert/strict";
import {
  discoveryStatus, consoleRows,
  visibleRows,
  visibleSelection,
  selectVisible,
  consoleSummary,
  fallback,
  average,
  artSource,
  copyField,
  titleId,
  canRemove,
  scale,
  Cache,
  category,
  titleOf,
  phase,
  graph,
  sample,
  toggle,
  resetsCheck,
} from "../ui/presentation.ts";
test("Thumbnails include misses, evict old entries and discard backdrops", () => {
  const cache = new Cache();
  for (let i = 0; i < 100; i++)
    cache.put(i, { icon: String(i), backdrop: "never" });
  assert.equal(cache.get(3), undefined);
  assert.equal(cache.get(4).icon, "4");
  assert.equal(cache.get(99).backdrop, undefined);
  cache.put(100, {});
  assert.ok(cache.get(100));
});
test("Friendly names and conservative labels", () => {
  assert.equal(titleOf("example.pkg", { title: "  " }), "example.pkg");
  assert.equal(titleOf("example.pkg", { title: "Example" }), "Example");
  assert.deepEqual(["gd", "gp", "ac", "xx"].map(category), [
    "Base game",
    "Update",
    "DLC",
    "Unknown",
  ]);
});
test("Speed samples stay bounded and gaps break the trace", () => {
  let points = [];
  for (let i = 1; i < 400; i++) points = sample(points, i * 250, i);
  assert.equal(points.length, 180);
  assert.equal(sample(points, 100000, NaN), points);
  points = sample(points, 151000, 5);
  assert.ok(points[0].ms >= 91000);
  assert.equal(graph(points).split("M").length, 3);
  assert.equal(graph([]), "");
});
test("Selection toggles preserve previous set and receiver edits reset checks", () => {
  const selected = new Set([2]);
  assert.deepEqual([...toggle(selected, 3)], [2, 3]);
  assert.deepEqual([...toggle(selected, 2)], []);
  assert.ok(resetsCheck({ local: "" }));
  assert.ok(!resetsCheck({ notify: true, recursive: true, automatic: false }));
});
test("Active, paused and uncertain states do not imply installation", () => {
  assert.equal(phase(true), "Transferring");
  assert.equal(phase(true, undefined, false, false, "Pausing"), "Pausing");
  assert.equal(phase(true, undefined, false, false, "Paused"), "Paused");
  assert.equal(phase(true, undefined, false, false, "Resuming"), "Resuming");
  assert.equal(phase(false, "Outcome uncertain"), "Outcome uncertain");
  assert.equal(phase(false, undefined, true), "Awaiting confirmation");
  assert.equal(
    phase(false, undefined, false, true),
    "Transfer reported complete",
  );
});
const cid = "UP0001-CUSA12345_00-1234567890ABCDEF";
const row = (id, content_id = cid) => ({ id, meta: { content_id } });
test("Embedded and inherited fields are independent and never change identity", () => {
  const cache = new Cache();
  cache.sync([row(1), row(2), row(3, cid.slice(0, 20) + "ADDON12345678901")]);
  cache.put(2, { title: "Patch", category: "gp", version: "2", icon: "own" });
  cache.put(3, { category: "ac" });
  assert.equal(cache.resolve(3).icon, undefined);
  cache.put(1, {
    category: "gd",
    title: "Game",
    icon: "base",
    backdrop: "sky",
  });
  assert.deepEqual(cache.resolve(2), {
    title: "Patch",
    category: "gp",
    version: "2",
    icon: "own",
    backdrop: "sky",
  });
  assert.equal(cache.resolve(3).icon, "base");
  assert.equal(cache.resolve(3).backdrop, "sky");
  assert.equal(cache.resolve(3).title, undefined);
  assert.equal(category(cache.resolve(3).category), "DLC");
  cache.put(2, { category: "gp", backdrop: "patch" });
  assert.equal(cache.resolve(2).icon, "base");
  assert.equal(cache.resolve(2).backdrop, "patch");
  assert.equal(cache.resolve(3).backdrop, undefined);
});
test("Reject ambiguous, missing, malformed, other region, edition and title matches", () => {
  for (const other of [
    "",
    cid.replace("UP", "EP"),
    cid.replace("12345", "12346"),
    cid.replace("_00", "_01"),
    cid.replace("CUSA", "C0SA"),
    cid.slice(0, -1) + "3",
  ]) {
    const cache = new Cache();
    cache.sync([row(1), row(2, other)]);
    cache.put(1, { category: "gd", icon: "base" });
    cache.put(2, { category: "gp" });
    assert.equal(cache.resolve(2).icon, undefined);
  }
  const cache = new Cache();
  cache.sync([row(1), row(2), row(3)]);
  cache.put(1, { category: "gd", icon: "a" });
  cache.put(3, { category: "gd", icon: "b" });
  for (const category of ["ac", "gp", "hb", null]) {
    cache.put(2, { category });
    assert.equal(cache.resolve(2).icon, undefined);
  }
});
test("Session survives clear completed, queue wins, eviction releases references", () => {
  const c = new Cache();
  c.sync([row(1), row(2)]);
  c.put(1, { category: "gd", icon: "a", backdrop: "sky" });
  c.put(2, { category: "gp" });
  c.sync([row(2)]);
  assert.equal(c.resolve(2).icon, "a");
  c.sync([]);
  c.sync([row(3), row(4)]);
  c.put(3, { category: "gp" });
  assert.equal(c.resolve(3).backdrop, "sky");
  c.put(4, { category: "gd", icon: "b" });
  assert.equal(c.resolve(3).icon, "b");
  assert.equal(c.resolve(3).backdrop, "sky");
  for (let i = 5; i <= 100; i++) c.put(i, {});
  c.put(3, { category: "gp" });
  assert.equal(c.resolve(3).icon, undefined);
  assert.equal(c.resolve(3).backdrop, undefined);
});
test("Category fallbacks, details sources and validated title IDs", () => {
  assert.deepEqual(["gd", "gp", "ac", "hb", undefined].map(fallback), [
    "base",
    "update",
    "dlc",
    "unknown",
    "unknown",
  ]);
  assert.equal(titleId(cid), "CUSA12345");
  assert.equal(titleId("bad"), undefined);
  assert.equal(artSource("x", "x"), "Embedded");
  assert.equal(artSource(null, "x"), "Inherited");
  assert.equal(artSource(), "Nexus fallback");
});
test("Menu protects active entry and handles clipboard rejection", async () => {
  assert.ok(!canRemove(2, 2));
  assert.ok(canRemove(1, 2));
  let value;
  assert.equal(
    await copyField("a.pkg", async (text) => (value = text)),
    "Copied",
  );
  assert.equal(value, "a.pkg");
  assert.equal(await copyField(undefined, assert.fail), "Unavailable");
  assert.equal(
    await copyField("a.pkg", async () => {
      throw Error();
    }),
    "Clipboard unavailable",
  );
});
test("Stepped MiB/s scale contains peaks and unavailable averages stay blank", () => {
  assert.equal(scale([]), 8);
  for (const rate of [56, 60, 64])
    assert.equal(scale([{ ms: 1, rate: rate * 1048576 }]), 64);
  assert.equal(scale([{ ms: 1, rate: 65 * 1048576 }]), 128);
  assert.equal(average(1000, 0), null);
  assert.equal(average(1000, 2000), 500);
});

const pkg = (id, category, tid = "TEST00001", status = "Pending") => ({
  id,
  status,
  meta: {
    category,
    content_id: "IV0000-" + tid + "_00-" + String(id).padStart(16, "0"),
  },
});
const base = pkg(1, "gd"),
  update = pkg(2, "gp"),
  dlc = pkg(3, "ac");
const missing = { TEST00001: "Absent" };
const present = { TEST00001: { Present: { bytes: "15444041728" } } };

test("one reported application per title, updates and DLC describe only the base", () => {
  const info = consoleRows([update, dlc, base], present);
  assert.equal(info.total, 1);
  assert.equal(info.present, 1);
  assert.equal(info.indicators.get(1).label, "Present");
  assert.equal(info.indicators.get(1).bytes, "15444041728");
  for (const id of [2, 3]) {
    assert.equal(info.indicators.get(id).label, "Base present");
    assert.match(info.indicators.get(id).hint, /does not confirm/);
  }
});

test("live queue order, removal and inactive bases recalculate dependencies", () => {
  const labels = (rows) =>
    Array.from(consoleRows(rows, missing).indicators.values(), (v) => v.label);
  assert.deepEqual(labels([update, base, dlc]), [
    "Base queued later",
    "Not found",
    "Base queued",
  ]);
  assert.deepEqual(labels([base, update, dlc]), [
    "Not found",
    "Base queued",
    "Base queued",
  ]);
  assert.deepEqual(labels([update, dlc]), ["Base not found", "Base not found"]);
  for (const status of [
    "Skipped",
    "Failed",
    "ReportedComplete",
    "Cancelled",
    "Uncertain",
  ]) {
    const info = consoleRows([{ ...base, status }, update], missing);
    assert.equal(info.indicators.get(2).label, "Base not found");
    assert.equal(info.indicators.get(2).warning, true);
  }
  assert.equal(
    consoleRows([update, base], missing).indicators.get(2).warning,
    true,
  );
  assert.equal(
    consoleRows([base, dlc], missing).indicators.get(3).warning,
    undefined,
  );
});

test("unavailable metadata and failed lookups cannot assert a missing dependency", () => {
  const info = consoleRows([pkg(7, null), pkg(8, "ac", "invalid"), base, dlc], {
    TEST00001: "Unknown",
  });
  for (const indicator of info.indicators.values()) {
    assert.equal(indicator.label, "Unknown");
    assert.equal(indicator.warning, undefined);
  }
  assert.equal(consoleRows([dlc], {}).indicators.get(3).label, "Not checked");
  assert.equal(
    consoleRows([pkg(7, null), update], missing).indicators.get(2).label,
    "Base not found",
  );
});

test("new rows reuse results only by title and the summary counts partial outcomes once", () => {
  const info = consoleRows(
    [base, dlc, pkg(4, "gd", "TEST00002"), pkg(5, "gp", "TEST00003")],
    {
      ...present,
      TEST00002: "Unknown",
      TEST00004: "Absent",
    },
  );
  assert.equal(info.indicators.get(3).label, "Base present");
  assert.equal(info.indicators.get(5).label, "Not checked");
  assert.deepEqual(
    [info.total, info.present, info.absent, info.unknown, info.unchecked],
    [3, 1, 0, 1, 1],
  );
  assert.match(
    consoleSummary(info, { phase: "Completed", checked: 1234 }, true),
    /Partial.*1 unknown.*1 not checked/,
  );
});

test("console summary distinguishes progress, verification, cancellation and stale results", () => {
  const info = consoleRows([base], {});
  assert.match(consoleSummary(info, undefined, false), /Test connection/);
  assert.match(
    consoleSummary(info, { phase: "Checking", progress: [2, 8] }, true),
    /2\/8/,
  );
  assert.match(consoleSummary(info, { phase: "Cancelled" }, true), /cancelled/);
  assert.match(consoleSummary(info, { phase: "Stale" }, true), /stale/);
  assert.match(
    consoleSummary(consoleRows([pkg(7, "gd", "bad")], {}), undefined, true),
    /No eligible/,
  );
});

test("base presence filters distinguish dependencies without changing execution order", () => {
  const rows = [update, base, dlc, pkg(5, null), pkg(6, "gd", "TEST00002")];
  const filter = (result, name) =>
    visibleRows(rows, consoleRows(rows, result).indicators, name).map(
      (x) => x.id,
    );
  assert.deepEqual(filter(present, "Title present"), [1]);
  assert.deepEqual(filter(present, "Base present"), [2, 3]);
  assert.deepEqual(filter(missing, "Title not found"), [1]);
  assert.deepEqual(filter(missing, "Dependency warnings"), [2]);
  assert.deepEqual(filter(missing, "Unknown or unchecked"), [5, 6]);
  assert.deepEqual(filter(present, "All packages"), [2, 1, 3, 5, 6]);
  assert.deepEqual(
    rows.map((r) => r.id),
    [2, 1, 3, 5, 6],
  );
});
test("bulk removal intersects live visibility and excludes the active package", () => {
  const rows = [update, base, dlc];
  const selection = new Set([1, 2, 3, 4]);
  const visible = visibleRows(
    rows,
    consoleRows(rows, present).indicators,
    "Base present",
  );
  assert.deepEqual(visibleSelection(visible, selection, 2), [3]);
  assert.deepEqual(visibleSelection([], selection, null), []);
  assert.deepEqual([...selectVisible(visible, selection, false)], [1, 4]);
  assert.deepEqual([...selectVisible(visible, new Set(), true)], [2, 3]);
  assert.deepEqual([...selection], [1, 2, 3, 4]);
});
test("unique title counts and disconnection are explicit", () => {
  const info = consoleRows([base, update, dlc], present);
  assert.match(
    consoleSummary(info, { phase: "Completed" }, true),
    /complete.*1 title present.*0 titles not found/,
  );
  assert.match(
    consoleSummary(info, { phase: "Unavailable" }, false),
    /Receiver unavailable/,
  );
});

test("discovery distinguishes silence, device-only and verified endpoints", () => {
  assert.match(discoveryStatus([], false), /No consoles/);
  assert.doesNotMatch(discoveryStatus([], true), /No consoles/);
  const device = { receivers: [] };
  assert.match(discoveryStatus([device], false), /No receiver verified/);
  assert.match(discoveryStatus([device, { receivers: [{}, {}] }], false), /2.*Select/);
});
