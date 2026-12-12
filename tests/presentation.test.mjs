import { test } from "node:test";
import assert from "node:assert/strict";
import {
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
