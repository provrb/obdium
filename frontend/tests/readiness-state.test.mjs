import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { normalizeReadinessTest, readinessLabels, replaceReadinessSnapshot, getReadinessSnapshot, getReadinessSnapshotGuard } from "../scripts/readiness-state.mjs";

test("supported completed and incomplete monitors have distinct states", () => {
  for (const complete of [true, false]) {
    const data = normalizeReadinessTest({ name: "Catalyst", available: true, complete });
    assert.deepEqual(data, { name: "Catalyst", available: true, complete, status: complete ? "complete" : "incomplete" });
    assert.deepEqual(readinessLabels(data), { availability: "SUPPORTED", completeness: complete ? "READY" : "NOT READY" });
  }
});

test("unsupported monitor never claims completion even if backend bit says complete", () => {
  const data = normalizeReadinessTest({ name: "Catalyst", available: false, complete: true });
  assert.deepEqual(data, { name: "Catalyst", available: false, complete: null, status: "unsupported" });
  assert.deepEqual(readinessLabels(data), { availability: "UNSUPPORTED", completeness: "NOT APPLICABLE" });
});

test("legacy Unknown and reserved monitors do not claim availability or completion", () => {
  for (const name of ["Unknown", "Reserved"]) {
    const data = normalizeReadinessTest({ name, available: true, complete: true });
    assert.deepEqual(data, { name, available: null, complete: null, status: "unknown" });
    assert.deepEqual(readinessLabels(data), { availability: "UNKNOWN", completeness: "UNKNOWN" });
  }
});

test("malformed or missing flags cannot become ready", () => {
  for (const input of [null, {}, { name: "Catalyst", available: "true", complete: true }]) {
    assert.equal(normalizeReadinessTest(input).status, "unknown");
  }
  const data = normalizeReadinessTest({ name: "Catalyst", available: true, complete: "false" });
  assert.equal(data.complete, null);
  assert.equal(readinessLabels(data).completeness, "UNKNOWN");
});

test("JSON snapshot contains data rather than localized presentation text", () => {
  replaceReadinessSnapshot([{ name: "Catalyst", available: true, complete: false }]);
  const result = getReadinessSnapshot();
  assert.deepEqual(JSON.parse(JSON.stringify(result)), [
    { name: "Catalyst", available: true, complete: false, status: "incomplete" },
  ]);
  result[0].complete = true;
  assert.equal(getReadinessSnapshot()[0].complete, false);
});

test("clearing or replacing snapshot discards previous observations", () => {
  replaceReadinessSnapshot([{ name: "Catalyst", available: true, complete: true }]);
  assert.deepEqual(replaceReadinessSnapshot(null), []);
  assert.deepEqual(getReadinessSnapshot(), []);
  replaceReadinessSnapshot([{ name: "Misfire", available: false, complete: false }]);
  assert.deepEqual(replaceReadinessSnapshot([]), []);
});

test("production export uses the shared snapshot, not DOM labels, and disconnect clears it", () => {
  const main = readFileSync(new URL("../scripts/main.js", import.meta.url), "utf8");
  const events = readFileSync(new URL("../scripts/events.js", import.meta.url), "utf8");
  const start = main.indexOf('imTestExportButton.addEventListener');
  const end = main.indexOf('const vinExportButton', start);
  assert.ok(start >= 0 && end > start);
  const block = main.slice(start, end);
  assert.match(block, /getReadinessSnapshot\(\)/);
  assert.match(block, /!window\.connected \|\| totalJSON\.length === 0/);
  assert.doesNotMatch(block, /test-availability|test-completeness|\.textContent/);
  assert.match(events, /window\.connected = false;\s*replaceReadinessSnapshot\(\[\]\);/);
  assert.match(events, /listen\("update-readiness-tests", \(event\) => \{\s*if \(!window\.connected\) return;/);
});

test("readiness export guard is revoked by every replacement, even identical observations", () => {
  const observation = [{ name: "Catalyst", available: true, complete: true }];
  replaceReadinessSnapshot(observation);
  const current = getReadinessSnapshotGuard();
  assert.equal(current(), true);
  replaceReadinessSnapshot(observation);
  assert.equal(current(), false);
  const refreshed = getReadinessSnapshotGuard();
  replaceReadinessSnapshot([]);
  assert.equal(refreshed(), false);
});

test("production readiness export revalidates after the file picker", async () => {
  const main = readFileSync(new URL("../scripts/main.js", import.meta.url), "utf8");
  const start = main.indexOf("imTestExportButton.addEventListener");
  const end = main.indexOf("const vinExportButton", start);
  assert.ok(start >= 0 && end > start);
  const observation = [{ name: "Catalyst", available: true, complete: true }];
  const writes = [];
  let choosePath;
  let handler;
  const connection = { connected: true };
  runInNewContext(main.slice(start, end), {
    imTestExportButton: { addEventListener(name, callback) {
      assert.equal(name, "click");
      handler = callback;
    } },
    window: connection,
    getReadinessSnapshot, getReadinessSnapshotGuard,
    save: () => new Promise((resolve) => { choosePath = resolve; }),
    writeFile: async (options) => writes.push(options),
    addNotification() {},
    console: { error: () => assert.fail("unexpected export failure") },
  });
  replaceReadinessSnapshot(observation);
  let pending = handler();
  replaceReadinessSnapshot(observation);
  choosePath("/chosen/replaced.json");
  await pending;
  assert.equal(writes.length, 0);
  pending = handler();
  connection.connected = false;
  replaceReadinessSnapshot([]);
  connection.connected = true;
  replaceReadinessSnapshot(observation);
  choosePath("/chosen/reconnected.json");
  await pending;
  assert.equal(writes.length, 0);
  pending = handler();
  choosePath("/chosen/current.json");
  await pending;
  assert.equal(writes.length, 1);
  assert.equal(writes[0].path, "/chosen/current.json");
  assert.equal(JSON.parse(writes[0].contents)[0].status, "complete");
});

test("actual readiness listener renders distinct states as literal text", () => {
  const source = readFileSync(new URL("../scripts/events.js", import.meta.url), "utf8");
  const start = source.indexOf('const readinessTests =');
  const end = source.indexOf('listen("update-command-output"', start);
  assert.ok(start >= 0 && end > start);
  const list = { children: [], replaceChildren() { this.children = []; }, appendChild(row) { this.children.push(row); } };
  const connection = { connected: true };
  let handler;
  runInNewContext(source.slice(start, end), {
    window: connection,
    replaceReadinessSnapshot, readinessLabels,
    addNotification() {},
    listen(name, callback) {
      assert.equal(name, "update-readiness-tests");
      handler = callback;
    },
    document: {
      getElementById: () => list,
      createElement: () => {
        const fields = new Map();
        return {
          style: {}, innerHTML: "",
          querySelector(selector) {
            if (!fields.has(selector)) fields.set(selector, { textContent: "" });
            return fields.get(selector);
          },
        };
      },
    },
  });
  handler({ payload: [
    { name: "<img src=x onerror=alert(1)>", available: true, complete: true },
    { name: "Catalyst", available: true, complete: false },
    { name: "Misfire", available: false, complete: true },
    { name: "Unknown", available: false, complete: false },
  ] });
  assert.equal(list.children.length, 4);
  assert.doesNotMatch(list.children[0].innerHTML, /onerror/);
  assert.equal(list.children[0].querySelector("#test-name").textContent, "TEST: <img src=x onerror=alert(1)>");
  assert.deepEqual(list.children.map(row => row.querySelector("#test-completeness").textContent),
    ["READY", "NOT READY", "NOT APPLICABLE", "UNKNOWN"]);
  handler({ payload: null });
  assert.equal(list.children.length, 0);
  connection.connected = false;
  handler({ payload: [{ name: "Catalyst", available: true, complete: true }] });
  assert.equal(list.children.length, 0);
  assert.deepEqual(getReadinessSnapshot(), []);
});
