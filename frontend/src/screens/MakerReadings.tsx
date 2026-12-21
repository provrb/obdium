// Maker readings: what this car can tell beyond the standard ones. The list
// comes from the VIN, and a check finds out which of them the car answers.

import { Search } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { SOURCES } from "../../prototype/space/sources";
import { unsupported } from "../../prototype/space/telemetry";
import { AddReading } from "../../prototype/space/AddReading";
import { Dialog } from "../../prototype/shell/Dialog";
import { CheckProgress } from "../components/CheckProgress";
import { NotConnected } from "../components/NotConnected";
import { scrollFade } from "../lib/scrollFade";
import { useStore } from "../lib/store";
import { connection, vehicle } from "../state/connection";
import {
  checkCar,
  commonFrom,
  loadCars,
  maker,
  pickCar,
  stopCheck,
  toggleLive,
  type Computers,
  type Confidence,
  type MakerReading,
  type Reached,
  type MakerValue,
  type WhichCar,
} from "../state/maker";
import { reportMatches, useSearchQuery } from "../state/ui";
import { Screen } from "./Screen";

const SCREEN = "maker-readings";

type Filter = "all" | "answered" | "live";
const FILTERS: { filter: Filter; label: string }[] = [
  { filter: "answered", label: "Answered" },
  { filter: "live", label: "On Live data" },
  { filter: "all", label: "All" },
];

/** Said only where there is a reason to doubt the number. */
const DOUBT: Record<Confidence, string> = {
  learned: "Learned on this car",
  confirmed: "",
  "other-years": "Confirmed on other model years",
  "other-model": "Confirmed on another model",
  "related-make": "Confirmed on a related make",
  unconfirmed: "Not confirmed on any car",
};

export const carName = ({ make, model, year }: WhichCar) => [year, make, model].filter(Boolean).join(" ");

const ASKS_EVERYONE = "Your adapter can only ask all of the car's computers at once, not one of them.";

/** Why a check found nothing, as far as it can tell. */
export function whyNone(computers: Computers | null, reached: Reached | null, car: WhichCar) {
  const text = ["Your car answered none of them."];
  if (computers?.refused) {
    const { refused } = computers;
    text.push(`${refused} of its computers replied, but only to say ${refused === 1 ? "it doesn't" : "they don't"} have these.`);
  } else if (reached === "alone") {
    text.push("Your adapter works for this: the engine computer answered a standard request sent only to it. It just didn't reply to these.");
  } else if (reached === "everyone") {
    text.push(`${ASKS_EVERYONE} Many cars only answer these when asked directly, so another adapter may find some.`);
  } else if (reached === "no") {
    text.push("Your adapter couldn't reach the engine computer, so this doesn't show what your car has.");
  } else if (computers) text.push("None of its computers replied. Make sure the ignition is on and check again.");
  if (!car.model) text.push("This is the list for any of the make's cars. If yours is listed, choose its model instead.");
  return text.join(" ");
}

export function valueText(value: MakerValue | null | undefined) {
  if (value === undefined) return "";
  if (value === null) return "No data";
  if (value.text) return value.text;
  return `${value.value.toLocaleString(undefined, { maximumFractionDigits: 3 })} ${value.unit}`.trim();
}

export function MakerReadings() {
  const { car, none, answered, computers, reached, live, values, check, problem, tried, partial } = useStore(maker, (s) => s);
  const connected = useStore(connection, (s) => s.connected);
  const demo = useStore(connection, (s) => s.demo);
  const quiet = useStore(connection, (s) => s.vehicleQuiet);
  const [picking, setPicking] = useState(false);
  const [chosen, setChosen] = useState<Filter | null>(null);
  const query = useSearchQuery(SCREEN);

  const filter = chosen ?? (answered ? "answered" : "all");
  const all = car?.readings ?? [];
  const passes: Record<Filter, (reading: MakerReading) => boolean> = {
    all: () => true,
    answered: (reading) => answered?.has(reading.id) ?? false,
    live: (reading) => live.includes(reading.id),
  };
  const shown = all.filter(
    (reading) => passes[filter](reading) && `${reading.name} ${reading.system} ${reading.technical}`.toUpperCase().includes(query),
  );
  // The ones every car shares go first. They are on Live data by themselves.
  const lacks = useStore(unsupported, (s) => s.ids);
  const common = SOURCES.flatMap((source) => {
    // The car's own standard answer comes before its maker's.
    const standard = source.id.startsWith("obd.") && !lacks.has(source.id);
    const from = !standard && answered?.size !== 0 && car?.common?.[source.id] ? commonFrom(source.id) : null;
    return from && `${source.name} ${source.category} ${from.technical}`.toUpperCase().includes(query) ? [{ source, from }] : [];
  });
  const matches = shown.length + common.length;
  useEffect(() => reportMatches(SCREEN, matches), [matches, query]);

  const systems = new Map<string, MakerReading[]>();
  for (const reading of shown) systems.set(reading.system, [...(systems.get(reading.system) ?? []), reading]);

  let summary = "Readings only your maker's cars have";
  if (check) summary = car ? `Checking your ${carName(car)}` : "Checking";
  else if (car) {
    const name = carName(car) + (car.model ? "" : ", model not listed");
    summary = `${name}. ${answered ? `Answered ${answered.size} of ${all.length}` : `${all.length} to try`}`;
  }

  let empty = "";
  if (!car) empty = none ? "There are no readings for this make." : "No car yet. Connect to read its VIN, or choose it yourself.";
  else if (shown.length === 0) {
    if (query) empty = common.length ? "" : "No matches.";
    else if (filter === "live") empty = common.length && answered ? "" : "None on Live data yet.";
    else if (filter === "answered") empty = answered ? whyNone(computers, reached, car) : "Check your car to find out which it answers.";
  }

  const cannot = !car || !connected || quiet || demo;
  const again = tried.length > 0;

  return (
    <Screen id={SCREEN}>
      <div className="screen-label">Maker readings</div>
      <div className="connection-details" role="status">
        {summary}
      </div>

      <div className="pid-toolbar">
        {check ? (
          <button className="btn" onClick={stopCheck}>
            Stop
          </button>
        ) : (
          <button className="btn primary" disabled={cannot} onClick={() => checkCar()}>
            {partial ? "Continue check" : again ? "Check again" : "Check my car"}
          </button>
        )}
        {!check && again && (
          <button className="btn" disabled={cannot} title="Also asks for what your car didn't answer before" onClick={() => checkCar(true)}>
            Check everything
          </button>
        )}
        <button className="btn" disabled={check !== null} onClick={() => setPicking(true)}>
          {car ? "Change car" : "Choose car"}
        </button>
        {car && (
          <div className="pid-filters">
            {FILTERS.map(({ filter: f, label }) => (
              <button key={f} className={filter === f ? "pid-filter active" : "pid-filter"} aria-pressed={filter === f} onClick={() => setChosen(f)}>
                {label}
                <span className="pid-filter-count">{all.filter(passes[f]).length}</span>
              </button>
            ))}
          </div>
        )}
      </div>

      <CheckProgress />
      {reached === "everyone" && !check && !!answered?.size && (
        <div className="monitor-empty">{ASKS_EVERYONE} Some readings need that, so another adapter may find more.</div>
      )}
      {problem && !check && <div className="monitor-empty">{problem}</div>}
      {car && !check && !answered && !problem && (
        <div className="monitor-empty">
          {demo
            ? "The demo recording has no maker readings. Connect to a real car to check it."
            : "Checking asks for each one once. It only reads. The main readings come first, and the rest can take a few minutes. Other readings wait until it's done. Do it parked, with the ignition on."}
        </div>
      )}
      {!connected && !car && !none && <NotConnected>Connect to your car to see the readings its maker added.</NotConnected>}
      {empty && (connected || car || none) && <div className="monitor-empty">{empty}</div>}

      <div className="maker-list fades" ref={scrollFade}>
        {common.length > 0 && (
          <section>
            <div className="agent-heading">Same on every car</div>
            <div className="maker-hint">
              {answered
                ? "OBDium picks the right request for your car. These are on Live data, and a Space that uses them works on other makes too. Everything else your car answered is below."
                : "OBDium picks the right request for your car. Check your car to find out which of these it has."}
            </div>
            <div className="maker-rows">
              {common.map(({ source, from }) => (
                <div className="maker-row" key={source.id}>
                  <div className="maker-name">
                    <span>{source.name}</span>
                    {DOUBT[from.confidence] && <small>{DOUBT[from.confidence]}</small>}
                  </div>
                  <span className="maker-value">{valueText(values.get(source.id))}</span>
                  <span className="pid-row-code">{from.technical}</span>
                  <span />
                  <AddReading name={source.name} />
                </div>
              ))}
            </div>
          </section>
        )}
        {[...systems].map(([system, readings]) => (
          <section key={system}>
            <div className="agent-heading">{system}</div>
            <div className="maker-rows">
              {readings.map((reading) => (
                <Row
                  key={reading.id}
                  reading={reading}
                  value={valueText(values.get(reading.id))}
                  live={live.includes(reading.id)}
                />
              ))}
            </div>
          </section>
        ))}
      </div>

      {picking && <CarPicker current={car} close={() => setPicking(false)} />}
    </Screen>
  );
}

/** One reading, as Maker readings and Computers show it. */
export function Row({ reading, value, live, hint }: { reading: MakerReading; value: string; live: boolean; hint?: string }) {
  const learned = reading.confidence === "learned";
  return (
    <div className="maker-row">
      <div className="maker-name">
        {/* Keyed by name, so a name just learned comes in with a flash. */}
        <span key={reading.name} className={learned ? "learned" : undefined}>
          {reading.name}
        </span>
        {DOUBT[reading.confidence] && <small className={learned ? "learned" : undefined}>{DOUBT[reading.confidence]}</small>}
        {hint && <small className="maker-maybe">{hint}</small>}
      </div>
      <span className="maker-value" title={value.length > 14 ? value : undefined}>
        {value}
      </span>
      <span className="pid-row-code">{reading.technical}</span>
      <button type="button" className={live ? "maker-live on" : "maker-live"} aria-pressed={live} onClick={() => toggleLive(reading)}>
        {live ? "Remove from Live data" : "Show on Live data"}
      </button>
      <AddReading name={reading.name} />
    </div>
  );
}

const THIS_YEAR = new Date().getFullYear();

/** For cars whose VIN doesn't say, and cars whose VIN says it wrong. */
function CarPicker({ current, close }: { current: WhichCar | null; close: () => void }) {
  const cars = useStore(maker, (s) => s.cars);
  const picked = useStore(maker, (s) => s.picked);
  const details = useStore(vehicle, (s) => s.details);
  const [query, setQuery] = useState("");
  const [year, setYear] = useState(String(current?.year ?? ""));
  useEffect(loadCars, []);

  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const rows = useMemo(
    () => (cars ?? []).flatMap(({ make, models }) => [...models.map((model) => ({ make, model })), { make, model: "" }]),
    [cars],
  );
  const shown = rows.filter((row) => {
    const text = `${row.make} ${row.model || "other model"}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
  const typedYear = Number(year);
  const badYear = year !== "" && !(Number.isInteger(typedYear) && typedYear >= 1996 && typedYear <= THIS_YEAR + 1);

  const pick = (car: WhichCar | null) => {
    pickCar(car);
    close();
  };

  return (
    <Dialog title="Choose your car" close={close}>
      <div className="maker-picker">
        <div className="maker-picker-fields">
          <label className="pk-search">
            <Search size={14} />
            <input autoFocus value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search make and model" aria-label="Search make and model" />
          </label>
          <label className="pid-field maker-year">
            <input
              value={year}
              inputMode="numeric"
              maxLength={4}
              placeholder="Year"
              aria-label="Model year"
              aria-invalid={badYear}
              onChange={(event) => setYear(event.target.value.replace(/\D/g, ""))}
            />
          </label>
        </div>
        {badYear && <div className="pid-form-hint problem">{`The year is from 1996 to ${THIS_YEAR + 1}. Leave it empty if you don't know.`}</div>}
        <div className="pk-list fades" ref={scrollFade}>
          {picked && details && !query && (
            <button className="pk-source" onClick={() => pick(null)}>
              <span className="pk-name">{`Use the VIN: ${carName(details)}`}</span>
            </button>
          )}
          {cars === null && <div className="pk-none">Loading</div>}
          {cars !== null && shown.length === 0 && <div className="pk-none">No matches. Try only the make.</div>}
          {shown.map(({ make, model }) => (
            <button key={`${make}/${model}`} className="pk-source" disabled={badYear} onClick={() => pick({ make, model, year: year ? typedYear : null })}>
              <span className="pk-name">{`${make} ${model || "other model"}`}</span>
            </button>
          ))}
        </div>
      </div>
    </Dialog>
  );
}
