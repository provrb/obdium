// The vehicle's emissions self-tests (monitors), as it last reported them.
// The Readiness screen and the Readiness widget both show these.

import { createStore } from "../lib/store";
import { emit, listen } from "../tauri";

export interface Test {
  name: string;
  available: boolean;
  complete: boolean;
  /** Finished since the engine was last started. Missing where the car doesn't say. */
  thisDrive?: boolean | null;
}

export type Status = "ready" | "not-ready" | "unsupported";

export const readiness = createStore({ tests: [] as Test[], loading: false });

// A monitor the vehicle has is either ready (its self-test has finished) or
// not ready yet. One it does not have is not supported.
export function statusOf(test: Test): Status {
  if (!test.available) return "unsupported";
  return test.complete ? "ready" : "not-ready";
}

export const STATUS_TEXT: Record<Status, string> = {
  ready: "Ready",
  "not-ready": "Not ready",
  unsupported: "Not supported",
};

/** What still needs to run comes first, then what is done, then the
 *  monitors this vehicle does not have. */
const ORDER: Record<Status, number> = { "not-ready": 0, ready: 1, unsupported: 2 };
export const inOrder = (tests: Test[]) => [...tests].sort((a, b) => ORDER[statusOf(a)] - ORDER[statusOf(b)]);

let givingUp: ReturnType<typeof setTimeout> | undefined;

export function readTests() {
  readiness.set({ loading: true });
  // A car that went quiet doesn't answer at all.
  clearTimeout(givingUp);
  givingUp = setTimeout(() => readiness.set({ loading: false }), 15000);
  emit("get-readiness-tests");
}

listen<Test[] | null>("update-readiness-tests", (payload) => {
  // The backend sends placeholders named "Unknown" when the vehicle gave
  // no answer; those are not tests.
  const tests = (payload ?? []).filter((test) => test.name && test.name !== "Unknown");
  clearTimeout(givingUp);
  readiness.set({ tests, loading: false });
});
