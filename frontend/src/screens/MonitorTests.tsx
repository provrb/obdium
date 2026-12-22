// Test results: what the car measured when it tested its own parts (service
// 06), next to the limits the maker set, and misfires per cylinder.

import { useEffect } from "react";
import { NotConnected } from "../components/NotConnected";
import { scrollFade } from "../lib/scrollFade";
import { useStore } from "../lib/store";
import { OUTCOME_TEXT, inChosenUnits, limitsText, misfires, resultText, sortTests, testTitle, type MonitorTest } from "../lib/testResults";
import { connection } from "../state/connection";
import { monitorTests, refreshMonitorTests, saveMonitorTests } from "../state/monitorTests";
import { settings } from "../state/settings";
import { reportMatches, ui, useSearchQuery } from "../state/ui";
import { Screen } from "./Screen";

const SCREEN = "monitor-tests";

function summaryOf(tests: MonitorTest[] | null, loading: boolean) {
  if (loading) return "Asking the car. This takes a few seconds.";
  if (!tests) return "What your car measured when it tested itself";
  const failed = tests.filter((t) => t.outcome === "failed").length;
  const ran = tests.filter((t) => t.outcome !== "not-run").length;
  if (tests.length === 0) return "No results reported";
  if (failed > 0) return `${failed} of ${ran} ${ran === 1 ? "result" : "results"} outside the limits`;
  if (ran === 0) return "No tests have run since the codes were cleared";
  return `All ${ran} results within the limits`;
}

export function MonitorTests() {
  const { tests, loading } = useStore(monitorTests, (s) => s);
  const connected = useStore(connection, (s) => s.connected);
  const demo = useStore(connection, (s) => s.demo);
  const quiet = useStore(connection, (s) => s.vehicleQuiet);
  const open = useStore(ui, (s) => s.screen === SCREEN);
  const query = useSearchQuery(SCREEN);

  // Asked for on the first visit; after that only with Refresh, since the
  // car is kept busy for a few seconds.
  useEffect(() => {
    if (open && connected && !quiet && !tests && !loading) refreshMonitorTests();
  }, [open, connected, quiet, tests, loading]);

  const units = useStore(settings, (s) => s.values.unitPreferences);
  const all = (tests ?? []).map((t) => inChosenUnits(t, units));
  const several = new Set(all.map((t) => t.ecu)).size > 1;
  const cylinders = misfires(all);
  const rows = sortTests(all.filter((t) => t.cylinder === null));
  const matching = (text: string) => text.toUpperCase().includes(query);
  const shown = rows.filter((t) => matching(`${testTitle(t)} ${OUTCOME_TEXT[t.outcome]}`));
  const shownCylinders = cylinders.filter((c) => matching(`Misfires ${c.label}`));
  const matches = shown.length + shownCylinders.length;
  useEffect(() => reportMatches(SCREEN, matches), [matches, query]);

  return (
    <Screen id={SCREEN}>
      <div className="screen-label">Misfires &amp; self-tests</div>
      <div className="connection-details" role="status">
        {summaryOf(tests, loading)}
      </div>
      <div className="button-row">
        <button className="btn primary" disabled={!connected || quiet || loading} onClick={refreshMonitorTests}>
          Refresh
        </button>
        <button className="btn" disabled={all.length === 0} onClick={() => saveMonitorTests(tests ?? [])}>
          Export
        </button>
      </div>

      {!connected && all.length === 0 && (
        <NotConnected>Connect to your car to see misfires per cylinder and how close each part is to its limit.</NotConnected>
      )}
      {connected && tests?.length === 0 && !loading && (
        <div className="monitor-empty">
          {demo ? "The demo recording has no test results." : "This car does not share its test results. Most cars built before 2008 do not."}
        </div>
      )}

      <div className="monitor-scroll fades" ref={scrollFade}>
        {shownCylinders.length > 0 && (
          <section>
            <div className="agent-heading">Misfires</div>
            <table className="monitor-table">
              <thead>
                <tr>
                  <th scope="col">Cylinder</th>
                  <th scope="col">This drive or the last</th>
                  <th scope="col">Average, last 10 drives</th>
                </tr>
              </thead>
              <tbody>
                {shownCylinders.map((row) => (
                  <tr key={row.label}>
                    <th scope="row">{row.label}</th>
                    <td className={row.latest ? "some" : undefined}>{row.latest ?? "Not reported"}</td>
                    <td className={row.average ? "some" : undefined}>{row.average ?? "Not reported"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
        )}
        {shown.length > 0 && (
          <section>
            <div className="agent-heading">Tests</div>
            <table className="monitor-table">
              <thead>
                <tr>
                  <th scope="col">Test</th>
                  <th scope="col">Result</th>
                  <th scope="col">Allowed</th>
                  <th scope="col">Outcome</th>
                </tr>
              </thead>
              <tbody>
                {shown.map((t) => (
                  <tr key={`${t.ecu}-${t.monitorId}-${t.testId}`} className={t.outcome}>
                    <th scope="row">
                      {testTitle(t)}
                      {several && <span className="monitor-ecu"> {t.ecu}</span>}
                    </th>
                    <td>{resultText(t)}</td>
                    <td>{limitsText(t)}</td>
                    <td className="outcome">{OUTCOME_TEXT[t.outcome]}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
        )}
      </div>
    </Screen>
  );
}
