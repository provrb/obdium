// Car check: one button instead of opening every page. It reads what the
// other pages read and shows what matters from each, with a way to the rest.

import { Check, ChevronRight, Circle, CircleSlash, LoaderCircle, type LucideIcon } from "lucide-react";
import { useState, type ReactNode } from "react";
import { NotConnected } from "../components/NotConnected";
import {
  findings,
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
import { dtcs } from "../state/dtcs";
import { settings, type UnitPreferences } from "../state/settings";
import { goToScreen, type ScreenId } from "../state/ui";
import { Screen } from "./Screen";

export function CarCheck() {
  const { running, result, problem } = useStore(carCheck, (s) => s);
  const connected = useStore(connection, (s) => s.connected);
  const quiet = useStore(connection, (s) => s.vehicleQuiet);
  const clearing = useStore(dtcs, (s) => s.clearing);
  const units = useStore(settings, (s) => s.values.unitPreferences);

  let summary = "Finds problems without opening every panel";
  if (running) summary = running.stopping ? "Stopping…" : "Scanning your car. Leave the ignition on.";
  else if (quiet) summary = "Your car isn't responding. Turn the ignition on to scan it.";
  else if (result) summary = [result.demo ? "Demo mode" : result.car, `scanned ${when(result.at)}`, !connected && "not connected now"].filter(Boolean).join(" · ");

  return (
    <Screen id="car-check">
      <div className="screen-label">Quick scan</div>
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
            {result ? "Scan again" : "Scan my car"}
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
          {result ? <Result key={result.at} check={result} units={units} /> : <Intro connected={connected} />}
        </>
      )}
    </Screen>
  );
}

function Intro({ connected }: { connected: boolean }) {
  return (
    <>
      <div className="cc-intro">
        <p>Reads your trouble codes, emissions readiness, misfires, self-tests, mileage, battery, temperatures and tires in one go, and shows only what needs a look.</p>
        <p>Takes a minute or two. Results stay here after you disconnect.</p>
      </div>
      {!connected && <NotConnected>Connect to your car to scan it.</NotConnected>}
    </>
  );
}

const STATE_TEXT: Record<StepState, string> = { waiting: "", running: "Reading…", done: "", "no-answer": "No answer" };
const STATE_ICON: Record<StepState, LucideIcon> = { waiting: Circle, running: LoaderCircle, done: Check, "no-answer": CircleSlash };

function Steps({ running }: { running: Running }) {
  const states = STEPS.map(({ id }) => running.steps[id]);
  const over = states.filter((state) => state === "done" || state === "no-answer").length;
  const part = states[3] === "running" && running.total ? running.done / running.total : 0;
  const full = ((over + part) / STEPS.length) * 100;
  return (
    <div className="cc-steps">
      <div className="readiness-progress" role="progressbar" aria-label="Scanning your car" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(full)}>
        <div className="readiness-progress-fill" style={{ width: `${full}%` }} />
      </div>
      {STEPS.map(({ id, name }) => {
        const state = running.steps[id];
        const Icon = STATE_ICON[state];
        return (
          <div key={id} className={`cc-step ${state}`}>
            <Icon size={15} aria-hidden="true" />
            {name}
            {STATE_TEXT[state] && <small>{STATE_TEXT[state]}</small>}
          </div>
        );
      })}
    </div>
  );
}

/** One subject. Its title leads to the page with all of it. */
function Section({ title, screen, children }: { title: string; screen?: ScreenId; children: ReactNode }) {
  return (
    <section>
      {screen ? (
        <button className="agent-heading cc-title" onClick={() => goToScreen(screen)}>
          {title} <ChevronRight size={16} aria-hidden="true" />
        </button>
      ) : (
        <div className="agent-heading cc-title">{title}</div>
      )}
      <dl className="cc-rows">{children}</dl>
    </section>
  );
}

const Row = ({ name, children }: { name: string; children: ReactNode }) => (
  <div>
    <dt>{name}</dt>
    <dd>{children}</dd>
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

/** What needs a look, and nothing else until it is asked for. */
function Result({ check, units }: { check: CarCheckResult; units: UnitPreferences }) {
  const [open, setOpen] = useState(false);
  const all = findings(check, units);
  const problems = all.filter((finding) => finding.level === "problem");
  const missing = unread(check);
  // Next to real problems, the smaller things are a line, not a list.
  const listed = problems.length ? problems : all;
  const also = [
    ...(problems.length ? all.filter((finding) => finding.level === "note").map((finding) => finding.text) : []),
    ...(check.changes.length ? [`${check.changes.length} ${check.changes.length === 1 ? "change" : "changes"} since the last scan`] : []),
  ];

  return (
    <div className="cc-result fades" ref={scrollFade}>
      <h2 className="cc-verdict">{verdict(check, all)}</h2>
      {listed.length > 0 && (
        <div className="cc-findings">
          {listed.map((finding) => (
            <FindingRow key={finding.text} finding={finding} />
          ))}
        </div>
      )}
      {also.length > 0 && <p className="cc-note">{`Also: ${also.join(", ")}.`}</p>}
      {(check.stopped || missing.length > 0) && (
        <p className="cc-note">
          {check.stopped && "This scan ended early. "}
          {missing.length > 0 && `Not read: ${missing.join(", ")}.`}
        </p>
      )}
      <button className="btn cc-more" aria-expanded={open} onClick={() => setOpen(!open)}>
        {open ? "Hide details" : "Show details"}
      </button>
      {open && <Details check={check} units={units} />}
    </div>
  );
}

function Details({ check, units }: { check: CarCheckResult; units: UnitPreferences }) {
  const tests = (check.tests ?? []).map((test) => inChosenUnits(test, units));
  const ran = tests.filter((test) => test.outcome !== "not-run" && test.cylinder === null);
  const failed = sortTests(ran.filter((test) => test.outcome === "failed"));
  const cylinders = misfires(tests);
  const misfired = cylinders.filter((one) => one.latest);
  const has = (check.readiness ?? []).filter((test) => test.available);
  const waiting = has.filter((test) => !test.complete);
  const rows = readingRows(check, units);
  const clean = check.faults.filter((one) => one.faults.length === 0);

  return (
    <div className="cc-details">
      {check.comparedWith !== null && (
        <Section title="Since the last scan">
          <Row name={when(check.comparedWith)}>
            {check.changes.length === 0 && "Nothing changed"}
            {check.changes.map((change) => (
              <div key={change.text}>{change.text}</div>
            ))}
          </Row>
        </Section>
      )}

      {(check.odometers.length > 0 || rows.length > 0) && (
        <Section title="Readings" screen="dashboard">
          {check.odometers.map((one, i) => (
            <Row key={i} name={check.odometers.length > 1 ? `Mileage, ${odometerName(one)}` : "Mileage"}>
              {shown(one.km, "km", units)}
              {!one.sure && " (may be read wrong)"}
            </Row>
          ))}
          {rows.map(({ id, name, value }) => (
            <Row key={id} name={name}>
              {value}
            </Row>
          ))}
        </Section>
      )}

      {check.codes && (
        <Section title="Trouble codes" screen="view-dtcs">
          {check.codes.length === 0 && <Row name="Codes">None</Row>}
          {check.codes.map((code) => (
            <Row key={code.name + code.status} name={`${code.name}, ${code.status.toLowerCase()}`}>
              {code.title}
            </Row>
          ))}
        </Section>
      )}

      {check.faults.length > 0 && (
        <Section title="Other modules" screen="computers">
          {check.faults
            .filter((one) => one.faults.length > 0)
            .map((one) => (
              <Row key={one.computer} name={one.computer}>
                {one.faults.map((fault) => (
                  <div key={fault}>{fault}</div>
                ))}
              </Row>
            ))}
          {clean.length > 0 && <Row name="No faults">{clean.map((one) => one.computer).join(", ")}</Row>}
        </Section>
      )}

      {has.length > 0 && (
        <Section title="Emissions readiness" screen="readiness-tests">
          <Row name="Ready">{`${has.length - waiting.length} of ${has.length}`}</Row>
          {waiting.length > 0 && <Row name="Not finished">{`${waiting.map((test) => test.name).join(", ")}. An inspection can fail until they are.`}</Row>}
        </Section>
      )}

      {check.tests && (
        <Section title="Misfires & self-tests" screen="monitor-tests">
          {tests.length === 0 && <Row name="Results">{check.demo ? "The demo recording has none" : "This car doesn't share them"}</Row>}
          {ran.length > 0 && <Row name="Within the limits">{`${ran.length - failed.length} of ${ran.length}`}</Row>}
          {failed.map((test) => (
            <Row key={`${test.ecu}-${test.monitorId}-${test.testId}`} name={testTitle(test)}>{`${resultText(test)}. Allowed: ${limitsText(test)}`}</Row>
          ))}
          {cylinders.length > 0 && (
            <Row name="Misfires">
              {misfired.length
                ? misfired.map((one) => <div key={one.label}>{`${one.label === "All" ? "All cylinders" : `Cylinder ${one.label}`}: ${one.latest}`}</div>)
                : cylinders.some((one) => one.latest === 0)
                  ? "None"
                  : "Not reported"}
            </Row>
          )}
        </Section>
      )}

      {check.values && <p className="cc-note">Only what your car shares is listed. A reading that isn't here wasn't given, which doesn't mean it's fine.</p>}
    </div>
  );
}
