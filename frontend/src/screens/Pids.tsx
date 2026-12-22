// PID List screen: every PID OBDium knows about, whether this vehicle
// supports it, and the user's own custom PIDs.

import { ChevronDown } from "lucide-react";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { sourceForLegacy } from "../../prototype/space/sources";
import { isEquation, onlyReads } from "../lib/equation";
import { scrollFade } from "../lib/scrollFade";
import { createStore, useStore } from "../lib/store";
import { notify } from "../state/notifications";
import { removeCard } from "../state/readings";
import { goToScreen, reportMatches, ui, useSearchQuery } from "../state/ui";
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

/** "known" is in the index, but no car has said whether it supports it. */
type Kind = "supported" | "unsupported" | "custom" | "known";
type Filter = "all" | Exclude<Kind, "known">;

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
  /** A car has said which of them it supports. */
  asked: false,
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
  if (payload) pids.set({ indexPids: payload, asked: true });
});

// The index is there to look through before any car is connected.
listen<IndexPid[]>("pid-index", (payload) => {
  if (!pids.get().asked) pids.set({ indexPids: payload });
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

function entries(indexPids: IndexPid[], customPids: CustomPid[], asked: boolean): Entry[] {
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
    kind: !asked ? "known" : pid.supported ? "supported" : "unsupported",
    name: pid.pidName,
    mode: pid.mode,
    pid: pid.pid,
    equation: pid.formula,
    unit: pid.unit,
  }));

  // The user's own PIDs first, then what the vehicle supports, then the rest.
  const order: Record<Kind, number> = { custom: 0, supported: 1, known: 1, unsupported: 2 };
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
const TAGS: Record<Kind, string> = { supported: "Supported", unsupported: "Not supported", custom: "Custom", known: "" };

export function Pids() {
  const { indexPids, customPids, asked } = useStore(pids, (s) => s);
  const [filter, setFilter] = useState<Filter>("all");
  const [formOpen, setFormOpen] = useState(false);
  // Keys of rows whose details are open.
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const query = useSearchQuery("edit");

  const here = useStore(ui, (s) => s.screen === "edit");
  const missing = indexPids.length === 0;
  useEffect(() => {
    if (here && missing) emit("get-pid-index");
  }, [here, missing]);

  const all = entries(indexPids, customPids, asked);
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
    !asked
      ? "Look up standard PIDs, or add your own"
      : `Your car supports ${counts.supported} of ${indexPids.length} known standard PIDs${customPids.length ? ` · ${customPids.length} custom` : ""}`;

  let emptyText = "";
  if (visible === 0) {
    if (all.length === 0) emptyText = "NO PIDS.";
    else if (filter === "custom" && customPids.length === 0)
      emptyText = "NO CUSTOM PIDS. USE ADD CUSTOM PID TO TRACK YOUR OWN.";
    else if (!asked && !query && filter !== "all") emptyText = "CONNECT TO SEE WHAT YOUR CAR SUPPORTS.";
    else emptyText = "NO MATCHES.";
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
        PID index
      </div>
      <div className="connection-details" id="pid-summary">
        {summary}
      </div>

      <div className="pid-toolbar">
        <button className="btn primary" id="pid-add" disabled={formOpen} onClick={() => setFormOpen(true)}>
          Add custom PID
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
      <div id="pid-list" className="pid-list fades" ref={scrollFade}>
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

// Grouped by what they measure, so you look in one row instead of reading a
// list of thirty.
const UNIT_GROUPS: { name: string; units: string[] }[] = [
  { name: "Temperature", units: ["°C", "°F"] },
  { name: "Speed", units: ["RPM", "km/h", "mph"] },
  { name: "Pressure", units: ["kPa", "Pa", "PSI"] },
  { name: "Electrical", units: ["V", "mA"] },
  { name: "Flow", units: ["g/s", "Kg/s", "L/h", "gal/h", "mg/stroke"] },
  { name: "Torque", units: ["Nm", "ft-lb"] },
  { name: "Distance", units: ["km", "mi", "m", "ft"] },
  { name: "Time", units: ["s", "mins", "h"] },
  { name: "Other", units: ["%", "°", "ppm", "ratio"] },
];

// The backend spells this one with a capital.
const unitLabel = (unit: string) => (unit === "Kg/s" ? "kg/s" : unit);

function UnitPicker({ value, onChange }: { value: string; onChange: (unit: string) => void }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) return;
    const onPress = (event: PointerEvent) => !box.current?.contains(event.target as Node) && setOpen(false);
    // Escape closes this, not the form around it.
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      setOpen(false);
      toggle.current?.focus();
    };
    document.addEventListener("pointerdown", onPress);
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("pointerdown", onPress);
      document.removeEventListener("keydown", onKey, true);
    };
  }, [open]);

  const option = (unit: string, label: string) => (
    <button
      key={unit}
      type="button"
      className={"unit-option" + (unit === value ? " on" : "")}
      aria-pressed={unit === value}
      onClick={() => {
        onChange(unit);
        setOpen(false);
        toggle.current?.focus();
      }}
    >
      {label}
    </button>
  );

  return (
    <div className="unit-picker" ref={box}>
      <button
        type="button"
        className={"unit-toggle" + (value ? "" : " none")}
        id="pid-form-unit"
        ref={toggle}
        aria-label={`Unit: ${value ? unitLabel(value) : "none"}`}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {value ? unitLabel(value) : "None"}
        <ChevronDown size={14} />
      </button>
      {open && (
        <div className="unit-menu" role="group" aria-label="Unit">
          {UNIT_GROUPS.map((group) => (
            <div className="unit-group" key={group.name}>
              <span>{group.name}</span>
              <div>{group.units.map((unit) => option(unit, unitLabel(unit)))}</div>
            </div>
          ))}
          <div className="unit-group">
            <span>No unit</span>
            <div>{option("", "None")}</div>
          </div>
        </div>
      )}
    </div>
  );
}

interface FormValues {
  name: string;
  mode: string;
  pid: string;
  equation: string;
  unit: string;
}

// The first thing still wrong with the form, or null when it can be tracked.
function formProblem({ name, mode, pid, equation }: FormValues, customPids: CustomPid[]): string | null {
  if (!name) return "Enter a name. It is shown on Live data.";
  if (customPids.some((other) => other.name.toUpperCase() === name.toUpperCase())) {
    return "A PID with that name already exists.";
  }
  if (sourceForLegacy(name)) return "Live data already has a reading with that name.";
  if (!/^[0-9A-F]{2}$/.test(mode)) return "Mode is two hex digits, like 01 or 22.";
  if (!onlyReads(mode)) return "Only modes that read are allowed: 01, 02, 05, 06, 09, 1A, 21 and 22.";
  if (!/^([0-9A-F]{2}){1,3}$/.test(pid)) return "PID is two, four or six hex digits, like 0C or 1234.";
  if (!equation) return "Enter the equation that turns the reply into a number, like (256*A+B)/4.";
  if (!/^[A-E0-9+\-*/%^().\s]+$/.test(equation)) {
    return "Only A to E, numbers and + - * / % ^ ( ) are allowed.";
  }
  if (!/[A-E]/.test(equation)) return "Use at least one byte from the reply: A, B, C, D or E.";
  if (!isEquation(equation)) return "The equation isn't complete. Check the brackets and signs.";
  return null;
}

/** Adding a PID of your own: a panel between the toolbar and the list,
 *  the fields in one row, and the command it will send worked out as you
 *  type. */
function PidForm({ customPids, onClose }: { customPids: CustomPid[]; onClose: () => void }) {
  const [raw, setRaw] = useState({ name: "", mode: "", pid: "", equation: "" });
  const [unit, setUnit] = useState("");
  // What's wrong shows after trying to add, not while the form is empty.
  const [tried, setTried] = useState(false);
  const nameInput = useRef<HTMLInputElement>(null);

  useEffect(() => {
    nameInput.current?.focus();
    const onKey = (event: KeyboardEvent) => event.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const values: FormValues = {
    name: raw.name.trim(),
    mode: raw.mode.trim().replace("$", "").toUpperCase(),
    pid: raw.pid.trim().toUpperCase(),
    equation: raw.equation.trim().toUpperCase(),
    unit,
  };
  const problem = formProblem(values, customPids);
  const command = values.mode && values.pid ? `${values.mode}${values.pid}` : null;
  const field = (key: keyof typeof raw) => ({
    id: `pid-form-${key}`,
    value: raw[key],
    onChange: (event: { target: { value: string } }) => setRaw((r) => ({ ...r, [key]: event.target.value })),
    spellCheck: false,
    autoComplete: "off",
  });

  const submit = (event: FormEvent) => {
    event.preventDefault();
    setTried(true);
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
    notify({ key: "custom-pid", kind: "done", text: `${customPid.name} was added to Live data.`, action: { label: "View", run: () => goToScreen("dashboard") } });
    onClose();
  };

  return (
    <form className="pid-form" id="pid-form" aria-label="Add custom PID" onSubmit={submit}>
      <div className="pid-form-fields">
        <label className="pid-field name">
          <span>Name</span>
          <input type="text" placeholder="Transmission fluid temperature" maxLength={55} ref={nameInput} {...field("name")} />
        </label>
        <label className="pid-field mode">
          <span>Mode</span>
          <input type="text" className="code" placeholder="22" maxLength={2} {...field("mode")} />
        </label>
        <label className="pid-field pid">
          <span>PID</span>
          <input type="text" className="code" placeholder="1234" maxLength={6} {...field("pid")} />
        </label>
        <label className="pid-field equation">
          <span>Equation</span>
          <input type="text" className="code" placeholder="(256*A+B)/4" title="A to E are the bytes of the reply, in order" {...field("equation")} />
        </label>
        <div className="pid-field unit">
          <span>Unit</span>
          <UnitPicker value={unit} onChange={setUnit} />
        </div>
        <div className="pid-field command">
          <span>Command</span>
          <div className="pid-command" id="pid-form-command">
            {command ?? "–"}
          </div>
        </div>
      </div>
      <div className="pid-form-footer">
        <span className={"pid-form-hint" + (tried && problem ? " problem" : "")} id="pid-form-hint">
          {problem ?? `Sends ${command} to your car every second and shows the result on Live data.`}
        </span>
        <button type="button" className="btn" id="pid-form-cancel" onClick={onClose}>
          Cancel
        </button>
        <button type="submit" className="btn primary" id="pid-form-track">
          Track PID
        </button>
      </div>
    </form>
  );
}
