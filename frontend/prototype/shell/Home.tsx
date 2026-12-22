// The homepage, where the app opens, which is also Quick scan: the logo and
// name, how the car is, and one scan. Its header is a dropdown with the
// earlier ones, and each row opens in place to show all of what was found.

import { ChevronDown, Download, Plug, RotateCw, Square, type LucideIcon } from "lucide-react";
import { useState } from "react";
import { Select } from "../../src/components/Select";
import { findings, unread, type CarCheckResult, type Finding } from "../../src/lib/carCheck";
import { dayOf, news, scanNames, scanRows, type ScanRow } from "../../src/lib/scanRows";
import { useStore } from "../../src/lib/store";
import { Screen } from "../../src/screens/Screen";
import { carCheck, saveCarCheck, startCarCheck, STEPS, stopCarCheck, type Running, type StepId, type StepState } from "../../src/state/carCheck";
import { connection, connectWithChoices, portLabel, startDemo, vehicle } from "../../src/state/connection";
import { dtcs } from "../../src/state/dtcs";
import { settings, type UnitPreferences } from "../../src/state/settings";
import type { ScreenId } from "../../src/state/ui";
import { cars } from "./cars";
import { Logo } from "./Logo";
import { openPage, pageFor } from "./nav";

type Phase = "off" | "connecting" | "quiet" | "live" | "scanning";

/** The line under the name: how things are, and what a click on it opens. */
interface Status {
  text: string;
  side?: string;
  open?: () => void;
}

function percent(running: Running) {
  const over = STEPS.filter(({ id }) => ["done", "no-answer"].includes(running.steps[id])).length;
  const part = running.steps.readings === "running" && running.total ? running.done / running.total : 0;
  return Math.round(((over + part) / STEPS.length) * 100);
}

/** The first thing to know about a scan. */
function headline(check: CarCheckResult, units: UnitPreferences): { text: string; finding?: Finding } {
  const all = findings(check, units);
  // Codes that are only pending are no problem yet, but no clean car either.
  const finding = all.find((one) => one.level === "problem") ?? all.find((one) => one.screen === "view-dtcs");
  if (finding) return { text: finding.text, finding };
  if (check.codes === null) return { text: "Couldn't read the trouble codes" };
  return { text: check.stopped || unread(check).length ? "No problems in what was read" : "No problems found" };
}

const connect = () => openPage("connect-settings");

function useHome() {
  const { connected, connectDisabled, vehicleQuiet, serialPort } = useStore(connection, (s) => s);
  const details = useStore(vehicle, (s) => s.details);
  const { result, current, running, problem, history } = useStore(carCheck, (s) => s);
  const lastCar = useStore(cars, (s) => s.list[0]?.vin);
  const clearing = useStore(dtcs, (s) => s.clearing);

  // Without a car, the last scan of the last one. With one, only its own.
  const vin = result ? result.vin : connected ? details?.vin : lastCar;
  const kept = (vin && history[vin]) || [];
  // One that isn't kept (stopped early, the demo's) comes first.
  const scans = result && !kept.some((one) => one.at === result.at) ? [result, ...kept] : kept;

  const phase: Phase = running ? "scanning" : !connected ? (connectDisabled ? "connecting" : "off") : vehicleQuiet ? "quiet" : "live";
  const act: { label: string; icon: LucideIcon; run: () => void; disabled?: boolean } | null =
    phase === "off"
      ? { label: "Connect", icon: Plug, run: () => (serialPort ? connectWithChoices() : connect()) }
      : phase === "scanning"
        ? { label: "Stop", icon: Square, run: stopCarCheck, disabled: running!.stopping }
        : phase === "live"
          ? { label: scans.length ? "Scan again" : "Scan my car", icon: RotateCw, run: () => void startCarCheck(), disabled: clearing }
          : null;
  return { phase, serialPort, running, problem, scans, current, act };
}

function statusOf({ phase, serialPort, running, problem, scans, current }: ReturnType<typeof useHome>, units: UnitPreferences, openRow: (id: ScanRow["id"]) => void): Status {
  const [latest] = scans;
  const lastScan = latest && `Last scan ${dayOf(latest.at)}`;
  const port = serialPort ? portLabel(serialPort) : undefined;
  if (phase === "scanning") return running!.stopping ? { text: "Stopping" } : { text: `Scanning, ${percent(running!)}%`, side: "Leave the ignition on" };
  if (phase === "off") return { text: "Connection not established", side: problem ?? lastScan ?? "Works with ELM327 adapters", open: connect };
  if (phase === "connecting") return { text: "Connecting", side: port, open: connect };
  if (phase === "quiet") return { text: "Your car isn't responding", side: "Check that the ignition is on", open: connect };
  if (problem) return { text: problem, side: "Check that the ignition is on", open: connect };
  // An earlier scan says how the car was, not how it is.
  if (!latest || !current) return { text: "Connected", side: lastScan ?? port, open: connect };
  const { text, finding } = headline(latest, units);
  const { screen, part } = finding ?? {};
  return { text, side: news(latest), open: screen ? () => openPage(screen) : part ? () => openRow(part) : undefined };
}

const NO_CAR: { name: string; say: string; open: () => void }[] = [
  { name: "Trouble codes", say: "Look up any code", open: () => openPage("view-dtcs") },
  { name: "Vehicle & VIN", say: "Decode any VIN", open: () => openPage("vin") },
  { name: "PID index", say: "Standard ones and your own", open: () => openPage("edit") },
  { name: "Manufacturer PIDs", say: "Browse by make", open: () => openPage("maker-readings") },
  { name: "Spaces", say: "Your own dashboards", open: () => openPage("library") },
  { name: "Demo car", say: "Example data, no adapter", open: startDemo },
];

const STEP_NAME: Record<StepId, string> = { codes: "Trouble codes", readiness: "Emissions readiness", tests: "Misfires & self-tests", readings: "Modules & readings" };
const STATE: Record<StepState, string> = { waiting: "Waiting", running: "Reading…", done: "Done", "no-answer": "No answer" };

export function Home() {
  const home = useHome();
  const { phase, running, scans, act } = home;
  const units = useStore(settings, (s) => s.values.unitPreferences);
  const [chosen, setChosen] = useState<number | null>(null);
  // Stays open from one scan to another, to compare them.
  const [opened, setOpened] = useState<ScanRow["id"] | null>(null);

  const scan = scans.find((one) => one.at === chosen) ?? scans[0];
  const names = scanNames(scans);
  const status = statusOf(home, units, (id) => {
    setChosen(null);
    setOpened(id);
  });
  const Icon = act?.icon;

  return (
    <Screen id="home">
      <div className="hm">
        <header>
          <Logo className={"hm-mark" + (phase === "scanning" || phase === "connecting" ? " busy" : "")} />
          <h1>
            OBDium <span>Alterra</span>
          </h1>
          <button className="hm-status" disabled={!status.open} onClick={status.open}>
            <span>{status.text}</span>
            {status.side && <small>{status.side}</small>}
          </button>
        </header>
        <section className="hm-panel" aria-label="Quick scan">
          <div className="hm-head">
            {!running && scan ? (
              <Select className="hm-pick" label="Scan" value={String(scan.at)} options={scans.map((one, i) => ({ value: String(one.at), label: names[i] }))} onChange={(value) => setChosen(Number(value))} />
            ) : (
              <span className="hm-title">{running ? "Scanning" : phase === "off" ? "Without a car" : "Quick scan"}</span>
            )}
            <span className="hm-acts">
              {!running && scan && (
                <button className="hm-act" title="Export this scan" aria-label="Export this scan" onClick={() => void saveCarCheck(scan)}>
                  <Download size={15} strokeWidth={1.9} aria-hidden="true" />
                </button>
              )}
              {act && Icon && (
                <button
                  className="hm-act"
                  disabled={act.disabled}
                  onClick={() => {
                    setChosen(null);
                    act.run();
                  }}
                >
                  <Icon size={14} strokeWidth={1.9} aria-hidden="true" />
                  {act.label}
                </button>
              )}
            </span>
          </div>
          <div className="hm-rows">
            {running ? (
              STEPS.map(({ id }) => (
                <div key={id} className={`hm-row ${running.steps[id]}`}>
                  <b>{STEP_NAME[id]}</b>
                  <span>
                    {STATE[running.steps[id]]}
                    {id === "readings" && running.steps[id] === "running" && running.total > 0 && <small>{`${running.done} of ${running.total}`}</small>}
                  </span>
                </div>
              ))
            ) : scan ? (
              <ScanRows scan={scan} units={units} opened={opened} open={setOpened} />
            ) : phase === "off" ? (
              NO_CAR.map((row) => (
                <button key={row.name} className="hm-row" onClick={row.open}>
                  <b>{row.name}</b>
                  <span>{row.say}</span>
                </button>
              ))
            ) : (
              STEPS.map(({ id }) => (
                <div key={id} className="hm-row waiting">
                  <b>{STEP_NAME[id]}</b>
                  <span>Not scanned</span>
                </div>
              ))
            )}
          </div>
        </section>
      </div>
    </Screen>
  );
}

/** Comes into view when it opens below the window's edge. */
function intoView(row: HTMLElement | null) {
  const page = row?.closest(".hm");
  if (!row || !page) return;
  const below = row.getBoundingClientRect().bottom + 28 - page.getBoundingClientRect().bottom;
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (below > 0) page.scrollBy({ top: below, behavior: calm ? "auto" : "smooth" });
}

interface RowsProps {
  scan: CarCheckResult;
  units: UnitPreferences;
  opened: ScanRow["id"] | null;
  open: (id: ScanRow["id"] | null) => void;
}

function ScanRows({ scan, units, opened, open }: RowsProps) {
  const missing = unread(scan);
  const notes = [scan.stopped && "This scan ended early.", missing.length > 0 && `Not read: ${missing.join(", ")}.`].filter(Boolean);
  const title = (screen: ScreenId) => pageFor(screen)?.title;
  return (
    <>
      {scanRows(scan, units).map(({ id, name, say, more, lines, screen }) => {
        const isOpen = id === opened;
        return (
          <div key={id} className={"hm-part" + (isOpen ? " open" : "")}>
            <button className="hm-row" aria-expanded={isOpen} onClick={() => open(isOpen ? null : id)}>
              <b>{name}</b>
              <span>
                {say}
                {more && <small>{more}</small>}
              </span>
              <ChevronDown size={15} aria-hidden="true" />
            </button>
            {isOpen && (
              <div className="hm-more" ref={intoView}>
                {lines.map(([what, value, extra], i) => (
                  <div key={i}>
                    <span>{what}</span>
                    <span>
                      {value}
                      {extra && <small>{extra}</small>}
                    </span>
                  </div>
                ))}
                {screen && (
                  <button className="hm-go" onClick={() => openPage(screen)}>
                    {`Open ${title(screen)}`}
                  </button>
                )}
              </div>
            )}
          </div>
        );
      })}
      {notes.length > 0 && <p className="hm-note">{notes.join(" ")}</p>}
    </>
  );
}
