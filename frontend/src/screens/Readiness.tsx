// I/M Readiness screen: which of the vehicle's emissions self-tests
// (monitors) have finished running.

import { useEffect, useState } from "react";
import { createStore, useStore } from "../lib/store";
import { isConnected } from "../state/connection";
import { addNotification } from "../state/notifications";
import { reportMatches, useSearchQuery } from "../state/ui";
import { chooseSavePath, emit, listen, writeText } from "../tauri";
import { Screen } from "./Screen";

interface Test {
  name: string;
  available: boolean;
  complete: boolean;
}

type Status = "ready" | "not-ready" | "unsupported";

const readiness = createStore({ tests: [] as Test[] });

// A monitor the vehicle has is either ready (its self-test has finished) or
// not ready yet. One it does not have is not supported.
function statusOf(test: Test): Status {
  if (!test.available) return "unsupported";
  return test.complete ? "ready" : "not-ready";
}

// On screen; caps come from pid-list.css. STATUS_LABELS is what search and
// the export use.
const STATUS_TEXT: Record<Status, string> = {
  ready: "Ready",
  "not-ready": "Not ready",
  unsupported: "Not supported",
};

const STATUS_LABELS: Record<Status, string> = {
  ready: "READY",
  "not-ready": "NOT READY",
  unsupported: "NOT SUPPORTED",
};

listen<Test[] | null>("update-readiness-tests", (payload) => {
  // The backend sends placeholders named "Unknown" when the vehicle gave
  // no answer; those are not tests.
  const tests = (payload ?? []).filter((test) => test.name && test.name !== "Unknown");
  addNotification("READINESS TESTS", "Updated I/M readiness test information.");
  readiness.set({ tests });
});

async function exportTests(tests: Test[]) {
  const path = await chooseSavePath({
    title: "Save as JSON",
    defaultPath: "readiness_tests.json",
    filters: [{ name: "JSON", extensions: ["json"] }],
  });
  if (!path) return;

  const report = tests.map((test) => ({
    name: test.name,
    available: test.available,
    complete: test.complete,
    status: STATUS_LABELS[statusOf(test)],
  }));

  try {
    await writeText(path, JSON.stringify(report, null, 2));
    addNotification("READINESS TESTS", "Saved the readiness tests.");
  } catch (error) {
    addNotification("READINESS TESTS", `Could not save the file: ${error}`);
  }
}

const EMPTY = "CONNECT TO A VEHICLE TO SEE WHICH OF ITS EMISSIONS SELF-TESTS HAVE FINISHED RUNNING.";

export function Readiness() {
  const tests = useStore(readiness, (s) => s.tests);
  const [emptyText, setEmptyText] = useState(EMPTY);
  const query = useSearchQuery("readiness-tests");

  // What still needs to run comes first, then what is done, then the
  // monitors this vehicle does not have.
  const order: Record<Status, number> = { "not-ready": 0, ready: 1, unsupported: 2 };
  const sorted = [...tests].sort((a, b) => order[statusOf(a)] - order[statusOf(b)]);
  const rowText = (test: Test) => test.name.toUpperCase() + STATUS_LABELS[statusOf(test)];
  const matches = sorted.filter((test) => rowText(test).includes(query)).length;
  useEffect(() => reportMatches("readiness-tests", matches), [matches, query]);

  const supported = tests.filter((test) => test.available);
  const ready = supported.filter((test) => test.complete).length;
  const waiting = supported.length - ready;

  let summary: string;
  if (tests.length === 0) summary = "VIEW STATUS OF INSPECTION/MAINTENANCE TESTS";
  else if (supported.length === 0) summary = "THIS VEHICLE DID NOT REPORT ANY SUPPORTED MONITORS";
  else if (waiting === 0) summary = `ALL ${supported.length} SUPPORTED MONITORS ARE READY`;
  else
    summary = `${ready} OF ${supported.length} SUPPORTED MONITORS ARE READY | ${waiting} STILL NEED${waiting === 1 ? "S" : ""} TO RUN`;

  return (
    <Screen id="readiness-tests">
      <div id="readiness-tests-header" className="screen-label">
        I/M READINESS TESTS
      </div>
      <div className="connection-details" id="readiness-summary">
        {summary}
      </div>
      <div className="button-row">
        <button
          id="readiness-test-refresh"
          className="btn primary"
          onClick={() => {
            if (!isConnected()) {
              setEmptyText("CONNECT TO A VEHICLE FIRST, THEN REFRESH.");
              return;
            }
            emit("get-readiness-tests");
          }}
        >
          Refresh
        </button>
        <button id="readiness-test-export" className="btn" disabled={tests.length === 0} onClick={() => exportTests(tests)}>
          Export
        </button>
      </div>
      <div className="readiness-progress" id="readiness-progress" style={supported.length === 0 ? { display: "none" } : undefined}>
        <div
          className="readiness-progress-fill"
          id="readiness-progress-fill"
          style={supported.length ? { width: `${(ready / supported.length) * 100}%` } : undefined}
        ></div>
      </div>
      <div className="readiness-empty" id="readiness-empty" style={tests.length === 0 ? undefined : { display: "none" }}>
        {emptyText}
      </div>
      <div id="readiness-tests-list" className="readiness-list">
        {sorted.map((test) => {
          const status = statusOf(test);
          return (
            <div
              key={test.name}
              className={`readiness-row ${status}`}
              style={rowText(test).includes(query) ? undefined : { display: "none" }}
            >
              <span className="readiness-row-name">{test.name}</span>
              <span className="readiness-row-tag">{STATUS_TEXT[status]}</span>
            </div>
          );
        })}
      </div>
    </Screen>
  );
}
