// PID List screen: every PID OBDium knows about, whether this vehicle
// supports it, and the user's own custom PIDs.

import { useEffect, useRef, useState, type FormEvent } from "react";
import { Dropdown } from "../components/Dropdown";
import { createStore, useStore } from "../lib/store";
import { addNotification } from "../state/notifications";
import { removeCard } from "../state/readings";
import { reportMatches, useSearchQuery } from "../state/ui";
import { emit, listen } from "../tauri";
import { Screen } from "./Screen";

const CUSTOM_PIDS_KEY = "customPids";

interface IndexPid {
  supported: boolean;
  pid: string;
  mode: string;
  unit: string;
  pidName: string;
  formula: string;
}

export interface CustomPid {
  name: string;
  mode: string;
  pid: string;
  unit: string;
  command: string;
  equation: string;
}

type Kind = "supported" | "unsupported" | "custom";
type Filter = "all" | Kind;

interface Entry {
  key: string;
  kind: Kind;
  name: string;
  mode: string;
  pid: string;
  equation: string;
  unit: string;
}

function loadCustomPids(): CustomPid[] {
  try {
    const saved = JSON.parse(localStorage.getItem(CUSTOM_PIDS_KEY) ?? "null");
    return Array.isArray(saved) ? saved.filter((pid) => pid?.name && pid?.command) : [];
  } catch {
    return [];
  }
}

const pids = createStore({
  indexPids: [] as IndexPid[],
  customPids: loadCustomPids(),
});

function saveCustomPids() {
  try {
    localStorage.setItem(CUSTOM_PIDS_KEY, JSON.stringify(pids.get().customPids));
  } catch {
    // Without storage, custom PIDs simply last until the app closes.
  }
}

// The backend forgets custom PIDs when the app closes, so hand the saved
// ones back to it: shortly after launch, and again on every connection.
function trackSavedPids() {
  pids.get().customPids.forEach((pid) => emit("track-custom-pid", pid));
}

setTimeout(trackSavedPids, 1500);
listen<{ connected: boolean }>("connection-status", (payload) => {
  if (payload.connected) trackSavedPids();
});

listen<IndexPid[] | null>("update-pids", (payload) => {
  const before = pids.get().indexPids;
  const indexPids = payload ?? [];
  const supported = (list: IndexPid[]) => list.filter((pid) => pid.supported).length;
  const shownNothing = before.length === 0 && pids.get().customPids.length === 0;
  if (supported(before) !== supported(indexPids) || shownNothing) {
    addNotification("PID INDEX", "Updated list of supported parameter ID's.");
  }
  pids.set({ indexPids });
});

function removeCustomPid(name: string) {
  pids.set(({ customPids }) => ({ customPids: customPids.filter((pid) => pid.name !== name) }));
  saveCustomPids();
  emit("remove-custom-pid", name);

  // Its card on the dashboard would otherwise sit there, frozen. A reading
  // that was already on its way can put the card back, so clear it again
  // once the backend has had time to stop.
  removeCard(name);
  setTimeout(() => removeCard(name), 2000);
}

function entries(indexPids: IndexPid[], customPids: CustomPid[]): Entry[] {
  const custom: Entry[] = customPids.map((pid) => ({
    key: `custom:${pid.name}`,
    kind: "custom",
    name: pid.name,
    mode: pid.mode.replace("$", ""),
    pid: pid.pid,
    equation: pid.equation,
    unit: pid.unit,
  }));

  const index: Entry[] = indexPids.map((pid) => ({
    key: `${pid.mode}${pid.pid}`,
    kind: pid.supported ? "supported" : "unsupported",
    name: pid.pidName,
    mode: pid.mode,
    pid: pid.pid,
    equation: pid.formula,
    unit: pid.unit,
  }));

  // The user's own PIDs first, then what the vehicle supports, then the rest.
  const order: Record<Kind, number> = { custom: 0, supported: 1, unsupported: 2 };
  return [...custom, ...index].sort((a, b) => order[a.kind] - order[b.kind]);
}

const searchText = (entry: Entry) => `${entry.name} ${entry.mode}${entry.pid}`.toUpperCase();

const FILTERS: { filter: Filter; label: string }[] = [
  { filter: "all", label: "All" },
  { filter: "supported", label: "Supported" },
  { filter: "unsupported", label: "Not supported" },
  { filter: "custom", label: "Custom" },
];

// Shown in caps by pid-list.css.
const TAGS: Record<Kind, string> = { supported: "Supported", unsupported: "Not supported", custom: "Custom" };

export function Pids() {
  const { indexPids, customPids } = useStore(pids, (s) => s);
  const [filter, setFilter] = useState<Filter>("all");
  const [formOpen, setFormOpen] = useState(false);
  // Keys of rows whose details are open.
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const query = useSearchQuery("edit");

  const all = entries(indexPids, customPids);
  const shows = (entry: Entry) => (filter === "all" || entry.kind === filter) && searchText(entry).includes(query);
  const visible = all.filter(shows).length;
  useEffect(() => reportMatches("edit", visible), [visible, query, filter]);

  const count = (kind: Kind) => all.filter((entry) => entry.kind === kind).length;
  const counts: Record<Filter, number> = {
    all: all.length,
    supported: count("supported"),
    unsupported: count("unsupported"),
    custom: count("custom"),
  };

  const summary =
    indexPids.length === 0
      ? "CONNECT TO A VEHICLE TO SEE WHICH PIDS IT SUPPORTS"
      : `THIS VEHICLE SUPPORTS ${counts.supported} OF ${indexPids.length} KNOWN PIDS`;

  let emptyText = "";
  if (visible === 0) {
    if (all.length === 0) emptyText = "NOTHING TO SHOW YET. CONNECT TO A VEHICLE, OR ADD A PID OF YOUR OWN.";
    else if (filter === "custom" && customPids.length === 0)
      emptyText = "YOU HAVE NOT ADDED ANY PIDS. CLICK 'ADD PID' TO TRACK ONE OF YOUR OWN.";
    else emptyText = "NO PIDS MATCH.";
  }

  const toggleRow = (key: string) =>
    setExpanded((open) => {
      const next = new Set(open);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });

  return (
    <Screen id="edit">
      <div id="pid-list-header" className="screen-label">
        PID LIST
      </div>
      <div className="connection-details" id="pid-summary">
        {summary}
      </div>

      <div className="pid-toolbar">
        <button className="btn" id="pid-add" disabled={formOpen} onClick={() => setFormOpen(true)}>
          Add PID
        </button>
        <div className="pid-filters">
          {FILTERS.map(({ filter: f, label }) => (
            <button key={f} className={filter === f ? "pid-filter active" : "pid-filter"} data-filter={f} onClick={() => setFilter(f)}>
              {label}
              <span className="pid-filter-count">{counts[f]}</span>
            </button>
          ))}
        </div>
      </div>

      {formOpen && <PidForm customPids={customPids} onClose={() => setFormOpen(false)} />}

      <div className="pid-empty" id="pid-empty" style={visible > 0 ? { display: "none" } : undefined}>
        {emptyText}
      </div>
      <div id="pid-list" className="pid-list">
        {all.map((entry) => (
          <div
            key={entry.key}
            className={`pid-row ${entry.kind}${expanded.has(entry.key) ? " expanded" : ""}`}
            data-kind={entry.kind}
            style={shows(entry) ? undefined : { display: "none" }}
          >
            <div className="pid-row-main" onClick={() => toggleRow(entry.key)}>
              <span className="pid-row-name">{entry.name}</span>
              <span className="pid-row-code">{`${entry.mode} ${entry.pid}`.toUpperCase()}</span>
              <span className="pid-row-tag">{TAGS[entry.kind]}</span>
            </div>
            <div className="pid-row-details">
              <Detail label="MODE" value={`$${entry.mode}`.toUpperCase()} />
              <Detail label="PID" value={entry.pid.toUpperCase()} />
              <Detail label="COMMAND" value={`${entry.mode}${entry.pid}`.toUpperCase()} />
              <Detail label="EQUATION" value={entry.equation} />
              <Detail label="UNIT" value={entry.unit} />
              {entry.kind === "custom" && (
                <button
                  className="pid-row-remove"
                  onClick={() => {
                    setExpanded((open) => {
                      const next = new Set(open);
                      next.delete(entry.key);
                      return next;
                    });
                    removeCustomPid(entry.name);
                  }}
                >
                  Remove
                </button>
              )}
            </div>
          </div>
        ))}
      </div>
    </Screen>
  );
}

function Detail({ label, value }: { label: string; value: string }) {
  return (
    <div className="pid-detail">
      <div className="pid-detail-label">{label}</div>
      <div className="pid-detail-value">{value || "N/A"}</div>
    </div>
  );
}

const UNITS: { value: string; label: string }[] = [
  { value: "", label: "NONE" },
  { value: "%", label: "%" },
  { value: "RPM", label: "RPM" },
  { value: "°C", label: "°C" },
  { value: "°F", label: "°F" },
  { value: "°", label: "° (DEGREES)" },
  { value: "kPa", label: "KPA" },
  { value: "Pa", label: "PA" },
  { value: "PSI", label: "PSI" },
  { value: "V", label: "V" },
  { value: "mA", label: "MA" },
  { value: "km/h", label: "KM/H" },
  { value: "mph", label: "MPH" },
  { value: "km", label: "KM" },
  { value: "mi", label: "MI" },
  { value: "m", label: "M" },
  { value: "ft", label: "FT" },
  { value: "s", label: "S" },
  { value: "mins", label: "MINS" },
  { value: "h", label: "H" },
  { value: "g/s", label: "G/S" },
  { value: "Kg/s", label: "KG/S" },
  { value: "L/h", label: "L/H" },
  { value: "gal/h", label: "GAL/H" },
  { value: "Nm", label: "NM" },
  { value: "ft-lb", label: "FT-LB" },
  { value: "ppm", label: "PPM" },
  { value: "mg/stroke", label: "MG/STROKE" },
  { value: "ratio", label: "RATIO" },
];

interface FormValues {
  name: string;
  mode: string;
  pid: string;
  equation: string;
  unit: string;
}

// The first thing still wrong with the form, or null when it can be tracked.
function formProblem({ name, mode, pid, equation }: FormValues, customPids: CustomPid[]): string | null {
  if (!name) return "GIVE THE PID A NAME. IT BECOMES THE TITLE OF ITS CARD ON THE OBD OVERVIEW.";
  if (customPids.some((other) => other.name.toUpperCase() === name.toUpperCase())) {
    return "YOU ALREADY HAVE A PID WITH THAT NAME.";
  }
  if (!/^[0-9A-F]{2}$/.test(mode)) return "MODE IS TWO HEX DIGITS, FOR EXAMPLE 01 OR 22.";
  if (!/^([0-9A-F]{2}){1,3}$/.test(pid)) return "PID IS TWO, FOUR OR SIX HEX DIGITS, FOR EXAMPLE 0C OR 1234.";
  if (!equation) return "ENTER THE EQUATION THAT TURNS THE REPLY INTO A VALUE, FOR EXAMPLE (256*A+B)/4.";
  if (!/^[A-E0-9+\-*/%^().\s]+$/.test(equation)) {
    return "THE EQUATION CAN USE THE BYTES A TO E, NUMBERS, AND + - * / ( ).";
  }
  if (!/[A-E]/.test(equation)) return "THE EQUATION NEEDS AT LEAST ONE REPLY BYTE: A, B, C, D OR E.";
  return null;
}

function PidForm({ customPids, onClose }: { customPids: CustomPid[]; onClose: () => void }) {
  const [raw, setRaw] = useState({ name: "", mode: "", pid: "", equation: "" });
  const [unit, setUnit] = useState("");
  const nameInput = useRef<HTMLInputElement>(null);

  useEffect(() => nameInput.current?.focus(), []);

  const values: FormValues = {
    name: raw.name.trim(),
    mode: raw.mode.trim().replace("$", "").toUpperCase(),
    pid: raw.pid.trim().toUpperCase(),
    equation: raw.equation.trim().toUpperCase(),
    unit,
  };
  const problem = formProblem(values, customPids);
  const field = (key: keyof typeof raw) => ({
    value: raw[key],
    onChange: (event: { target: { value: string } }) => setRaw((r) => ({ ...r, [key]: event.target.value })),
    spellCheck: false,
    autoComplete: "off",
  });

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (problem !== null) return;

    const customPid: CustomPid = {
      name: values.name,
      mode: `$${values.mode}`,
      pid: values.pid,
      unit: values.unit,
      command: `${values.mode}${values.pid}`,
      equation: values.equation,
    };

    pids.set(({ customPids }) => ({ customPids: [...customPids, customPid] }));
    saveCustomPids();
    emit("track-custom-pid", customPid);
    addNotification("CUSTOM PID", `Now tracking ${customPid.name} on the OBD Overview.`);
    onClose();
  };

  return (
    <form className="pid-form" id="pid-form" onSubmit={submit}>
      <div className="pid-form-fields">
        <div className="pid-form-field name">
          <label htmlFor="pid-form-name">NAME</label>
          <input type="text" id="pid-form-name" placeholder="E.G. TRANS FLUID TEMP" maxLength={55} ref={nameInput} {...field("name")} />
        </div>
        <div className="pid-form-field mode">
          <label htmlFor="pid-form-mode">MODE</label>
          <input type="text" id="pid-form-mode" placeholder="22" maxLength={2} {...field("mode")} />
        </div>
        <div className="pid-form-field pid">
          <label htmlFor="pid-form-pid">PID</label>
          <input type="text" id="pid-form-pid" placeholder="1234" maxLength={6} {...field("pid")} />
        </div>
        <div className="pid-form-field equation">
          <label htmlFor="pid-form-equation">EQUATION</label>
          <input type="text" id="pid-form-equation" placeholder="(256*A+B)/4" {...field("equation")} />
        </div>
        <div className="pid-form-field">
          <span className="pid-form-label">UNIT</span>
          <Dropdown
            menuKey="pid-form-unit"
            toggleId="pid-form-unit"
            menuId="pid-form-unit-menu"
            text={UNITS.find((u) => u.value === unit)?.label ?? "NONE"}
            items={UNITS}
            onSelect={(value) => setUnit(value)}
          />
        </div>
        <div className="pid-form-field">
          <span className="pid-form-label">COMMAND</span>
          <div className="pid-form-command" id="pid-form-command">
            {values.mode && values.pid ? `${values.mode}${values.pid}` : "--"}
          </div>
        </div>
      </div>
      <div className="pid-form-footer">
        <div className="pid-form-hint" id="pid-form-hint">
          {problem ??
            `READY. OBDIUM WILL SEND ${values.mode}${values.pid} EVERY SECOND AND SHOW THE RESULT ON THE OBD OVERVIEW.`}
        </div>
        <button type="button" className="btn" id="pid-form-cancel" onClick={onClose}>
          Cancel
        </button>
        <button type="submit" className="btn primary" id="pid-form-track" disabled={problem !== null}>
          Track PID
        </button>
      </div>
    </form>
  );
}
