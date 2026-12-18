// Results of the car's own tests (service 06): asking for them, keeping them
// for as long as they belong to this car, and saving them.

import { createStore } from "../lib/store";
import { saveFile } from "../lib/saveFile";
import type { MonitorTest } from "../lib/testResults";
import { emit, listen } from "../tauri";
import { connection } from "./connection";

export const monitorTests = createStore({
  /** `null` until the car has been asked. */
  tests: null as MonitorTest[] | null,
  loading: false,
});

export function refreshMonitorTests() {
  if (monitorTests.get().loading) return;
  monitorTests.set({ loading: true });
  emit("get-monitor-tests");
}

// `null` means the car stopped answering: whatever was on screen stays.
listen<MonitorTest[] | null>("update-monitor-tests", (tests) =>
  monitorTests.set(tests ? { tests, loading: false } : { loading: false }),
);

// Results belong to one car: a new connection starts with none.
let wasConnected = false;
connection.subscribe(() => {
  const { connected } = connection.get();
  if (connected === wasConnected) return;
  wasConnected = connected;
  monitorTests.set(connected ? { tests: null, loading: false } : { loading: false });
});

export function saveMonitorTests(tests: MonitorTest[]) {
  return saveFile({
    title: "Save as JSON",
    defaultPath: "test_results.json",
    filters: [{ name: "JSON", extensions: ["json"] }],
    what: "the test results",
    saved: "Test results saved.",
    content: () => JSON.stringify(tests, null, 2),
  });
}
