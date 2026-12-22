// I/M Readiness screen: which of the vehicle's emissions self-tests
// (monitors) have finished running.

import { useEffect } from "react";
import { NotConnected } from "../components/NotConnected";
import { saveFile } from "../lib/saveFile";
import { scrollFade } from "../lib/scrollFade";
import { useStore } from "../lib/store";
import { connection } from "../state/connection";
import { inOrder, readiness, readTests, STATUS_TEXT, statusOf, type Status, type Test } from "../state/readiness";
import { reportMatches, useSearchQuery } from "../state/ui";
import { Screen } from "./Screen";

// What search and the export use.
const STATUS_LABELS: Record<Status, string> = {
  ready: "READY",
  "not-ready": "NOT READY",
  unsupported: "NOT SUPPORTED",
};

function exportTests(tests: Test[]) {
  const report = tests.map((test) => ({
    name: test.name,
    available: test.available,
    complete: test.complete,
    status: STATUS_LABELS[statusOf(test)],
    completeThisDrive: test.thisDrive ?? null,
  }));

  void saveFile({
    title: "Save as JSON",
    defaultPath: "readiness_tests.json",
    filters: [{ name: "JSON", extensions: ["json"] }],
    what: "the readiness tests",
    saved: "Readiness tests saved.",
    content: () => JSON.stringify(report, null, 2),
  });
}

export function Readiness() {
  const tests = useStore(readiness, (s) => s.tests);
  const loading = useStore(readiness, (s) => s.loading);
  const connected = useStore(connection, (s) => s.connected);
  const query = useSearchQuery("readiness-tests");

  const sorted = inOrder(tests);
  const rowText = (test: Test) => test.name.toUpperCase() + STATUS_LABELS[statusOf(test)];
  const matches = sorted.filter((test) => rowText(test).includes(query)).length;
  useEffect(() => reportMatches("readiness-tests", matches), [matches, query]);

  const supported = tests.filter((test) => test.available);
  const ready = supported.filter((test) => test.complete).length;
  const waiting = supported.length - ready;

  let summary: string;
  if (tests.length === 0) summary = "Check emissions monitor readiness";
  else if (supported.length === 0) summary = "No monitors reported";
  else if (waiting === 0) summary = `All ${supported.length} monitors are ready`;
  else
    summary = `${ready} of ${supported.length} monitors ready · ${waiting} pending`;

  return (
    <Screen id="readiness-tests">
      <div id="readiness-tests-header" className="screen-label">
        Emissions readiness
      </div>
      <div className="connection-details" id="readiness-summary">
        {summary}
      </div>
      <div className="button-row">
        <button
          id="readiness-test-refresh"
          className="btn primary"
          disabled={!connected || loading}
          onClick={readTests}
        >
          {loading ? "Refreshing…" : "Refresh"}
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
      {tests.length === 0 &&
        (connected ? (
          <div className="readiness-empty" id="readiness-empty">
            NO RESULTS YET. PRESS REFRESH.
          </div>
        ) : (
          <NotConnected>Connect to your car to see which emissions self-tests it has finished.</NotConnected>
        ))}
      <div id="readiness-tests-list" className="readiness-list fades" ref={scrollFade}>
        {sorted.map((test) => {
          const status = statusOf(test);
          return (
            <div
              key={test.name}
              className={`readiness-row ${status}`}
              style={rowText(test).includes(query) ? undefined : { display: "none" }}
            >
              <span className="readiness-row-name">{test.name}</span>
              {typeof test.thisDrive === "boolean" && (
                <span className="readiness-row-drive">{test.thisDrive ? "Finished this drive" : "Not finished this drive"}</span>
              )}
              <span className="readiness-row-tag">{STATUS_TEXT[status]}</span>
            </div>
          );
        })}
      </div>
    </Screen>
  );
}
