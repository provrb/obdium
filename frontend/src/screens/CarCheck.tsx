// Car check: one button instead of opening every page. It reads what the
// other pages read and shows what matters from each, with a way to the rest.

import type { ReactNode } from "react";
import { NotConnected } from "../components/NotConnected";
import {
  findings,
  mileageDiffers,
  odometerName,
  readingRows,
  shown,
  unread,
  verdict,
  when,
  type CarCheckResult,
  type Finding,
} from "../lib/carCheck";
import { scrollFade } from "../lib/scrollFade";
import { useStore } from "../lib/store";
import { inChosenUnits, limitsText, misfires, resultText, sortTests, testTitle } from "../lib/testResults";
import { carCheck, saveCarCheck, startCarCheck, STEPS, stopCarCheck, type Running, type StepState } from "../state/carCheck";
import { connection } from "../state/connection";
import { dtcs, sentence } from "../state/dtcs";
import { settings, type UnitPreferences } from "../state/settings";
import { goToScreen, type ScreenId } from "../state/ui";
import { Screen } from "./Screen";

export function CarCheck() {
  const { running, result, problem } = useStore(carCheck, (s) => s);
  const connected = useStore(connection, (s) => s.connected);
  const quiet = useStore(connection, (s) => s.vehicleQuiet);
  const clearing = useStore(dtcs, (s) => s.clearing);
  const units = useStore(settings, (s) => s.values.unitPreferences);

  let summary = "Everything in one go, so you don't have to open every page";
  if (running) summary = running.stopping ? "Stopping…" : "Checking your car. Leave the ignition on.";
  else if (quiet) summary = "Your car isn't responding. Turn the ignition on to check it.";
  else if (result) summary = [result.demo ? "Demo mode" : result.car, `checked ${when(result.at)}`, !connected && "not connected now"].filter(Boolean).join(" · ");

  return (
    <Screen id="car-check">
      <div className="screen-label">Car check</div>
      <div className="connection-details" role="status">
        {summary}
      </div>
      <div className="button-row">
        {running ? (
          <button className="btn" disabled={running.stopping} onClick={stopCarCheck}>
            Stop
          </button>
        ) : (
          <button className="btn primary" disabled={!connected || quiet || clearing} onClick={() => void startCarCheck()}>
            {result ? "Check again" : "Check my car"}
          </button>
        )}
        <button className="btn" disabled={!result || Boolean(running)} onClick={() => result && saveCarCheck(result)}>
          Export
        </button>
      </div>

      {running ? (
        <Steps running={running} />
      ) : (
        <>
          {problem && (
            <p className="cc-note" role="alert">
              {problem}
            </p>
          )}
          {result ? <Result check={result} units={units} /> : <Intro connected={connected} />}
        </>
      )}
    </Screen>
  );
}

function Intro({ connected }: { connected: boolean }) {
  return (
    <>
      <div className="cc-intro">
        <p>
          A shortcut for when you don't want to go through every page. One button reads your trouble codes, readiness, test results and misfires, plus mileage, battery,
          temperatures and tires where your car shares them. What needs a look comes first.
        </p>
        <p>It takes a minute or two and only reads. Results stay here after you disconnect, so you can look at them away from the car.</p>
      </div>
      {!connected && <NotConnected>Connect to your car to check it.</NotConnected>}
    </>
  );
}

const STATE_TEXT: Record<StepState, string> = { waiting: "", running: "Reading…", done: "Done", "no-answer": "No answer" };

function Steps({ running }: { running: Running }) {
  const states = STEPS.map(({ id }) => running.steps[id]);
  const over = states.filter((state) => state === "done" || state === "no-answer").length;
  const part = states[3] === "running" && running.total ? running.done / running.total : 0;
  const full = ((over + part) / STEPS.length) * 100;
  return (
    <div className="cc-steps">
      <div className="readiness-progress" role="progressbar" aria-label="Checking your car" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(full)}>
        <div className="readiness-progress-fill" style={{ width: `${full}%` }} />
      </div>
      {STEPS.map(({ id, name }) => (
        <div key={id} className={`cc-row ${running.steps[id]}`}>
          <span>{name}</span>
          <em>{STATE_TEXT[running.steps[id]]}</em>
        </div>
      ))}
    </div>
  );
}

function Section({ title, screen, link, children }: { title: string; screen?: ScreenId; link?: string; children: ReactNode }) {
  return (
    <section>
      <div className="cc-head">
        <div className="agent-heading">{title}</div>
        {screen && (
          <button className="cc-link" onClick={() => goToScreen(screen)}>
            {link}
          </button>
        )}
      </div>
      {children}
    </section>
  );
}

const Row = ({ name, value, tone = "" }: { name: ReactNode; value: ReactNode; tone?: string }) => (
  <div className={`cc-row ${tone}`}>
    <span>{name}</span>
    <em>{value}</em>
  </div>
);

function FindingRow({ finding }: { finding: Finding }) {
  const { screen } = finding;
  const text = (
    <>
      <b>{finding.text}</b>
      {finding.why && <small>{finding.why}</small>}
    </>
  );
  return screen ? (
    <button className={`cc-finding ${finding.level}`} onClick={() => goToScreen(screen)}>
      {text}
    </button>
  ) : (
    <div className={`cc-finding ${finding.level}`}>{text}</div>
  );
}

function Result({ check, units }: { check: CarCheckResult; units: UnitPreferences }) {
  const all = findings(check, units);
  const missing = unread(check);
  const tests = (check.tests ?? []).map((test) => inChosenUnits(test, units));
  const ran = tests.filter((test) => test.outcome !== "not-run" && test.cylinder === null);
  const failed = sortTests(ran.filter((test) => test.outcome === "failed"));
  const cylinders = misfires(tests);
  const has = (check.readiness ?? []).filter((test) => test.available);
  const waiting = has.filter((test) => !test.complete);
  const rows = readingRows(check, units);

  return (
    <div className="cc-result fades" ref={scrollFade}>
      <section>
        <h2 className="cc-verdict">{verdict(check, all)}</h2>
        {(check.stopped || missing.length > 0) && (
          <p className="cc-note">
            {check.stopped && "This check ended early. "}
            {missing.length > 0 && `Not read: ${missing.join(", ")}.`}
          </p>
        )}
        {all.length > 0 && (
          <div className="cc-findings">
            {all.map((finding) => (
              <FindingRow key={finding.text} finding={finding} />
            ))}
          </div>
        )}
      </section>

      {check.comparedWith !== null && (
        <Section title="Since the last check">
          <p className="cc-note">{`Compared with ${when(check.comparedWith)}.${check.changes.length ? "" : " Nothing changed."}`}</p>
          {check.changes.map((change) => (
            <div key={change.text} className={`cc-change ${change.kind}`}>
              {change.text}
            </div>
          ))}
        </Section>
      )}

      {check.codes && (
        <Section title="Trouble codes" screen="view-dtcs" link="What they mean">
          {check.codes.length === 0 && <Row name="Stored, pending and permanent" value="None" />}
          {check.codes.map((code) => (
            <Row
              key={code.name + code.status}
              name={
                <>
                  <code>{code.name}</code> {code.title}
                </>
              }
              value={sentence(code.status.toLowerCase())}
            />
          ))}
        </Section>
      )}

      {check.faults.length > 0 && (
        <Section title="Other computers" screen="computers" link="Open Computers">
          {check.faults.map((one) => (
            <div key={one.computer}>
              <Row name={one.computer} value={one.faults.length ? `${one.faults.length} stored` : "No faults"} />
              {one.faults.map((fault) => (
                <p key={fault} className="cc-fault">
                  {fault}
                </p>
              ))}
            </div>
          ))}
        </Section>
      )}

      {has.length > 0 && (
        <Section title="Readiness" screen="readiness-tests" link="All self-tests">
          <Row name="Emissions self-tests" value={`${has.length - waiting.length} of ${has.length} ready`} />
          {waiting.map((test) => (
            <Row key={test.name} name={test.name} value="Not ready" />
          ))}
        </Section>
      )}

      {check.tests && (
        <Section title="Test results" screen="monitor-tests" link="All results">
          {tests.length === 0 && <p className="cc-note">{check.demo ? "The demo recording has no test results." : "This car doesn't share its test results."}</p>}
          {ran.length > 0 && <Row name="Within the limits" value={`${ran.length - failed.length} of ${ran.length}`} />}
          {failed.map((test) => (
            <Row key={`${test.ecu}-${test.monitorId}-${test.testId}`} tone="bad" name={testTitle(test)} value={`${resultText(test)}, allowed: ${limitsText(test)}`} />
          ))}
          {cylinders.map((one) => (
            <Row key={one.label} name={one.label === "All" ? "Misfires, all cylinders" : `Misfires, cylinder ${one.label}`} value={one.latest ?? "Not reported"} />
          ))}
        </Section>
      )}

      {check.odometers.length > 0 && (
        <Section title="Mileage">
          {check.odometers.map((one, i) => (
            <Row key={i} name={one.sure ? odometerName(one) : `${odometerName(one)}, may be read wrong`} value={shown(one.km, "km", units)} tone={mileageDiffers(check) && one.sure ? "bad" : ""} />
          ))}
        </Section>
      )}

      {rows.length > 0 && (
        <Section title="Readings" screen="dashboard" link="Live data">
          {rows.map(({ id, name, value }) => (
            <Row key={id} name={name} value={value} />
          ))}
        </Section>
      )}
      {check.values && <p className="cc-note">Only what your car shares is listed. A reading that isn't here wasn't given, which doesn't mean it's fine.</p>}
    </div>
  );
}
