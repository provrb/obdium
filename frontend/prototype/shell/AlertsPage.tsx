// Alerts: the limits set on readings, and setting one.

import { Pencil, Plus, Search, Trash2, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { Select } from "../../src/components/Select";
import { Switch } from "../../src/components/Switch";
import { scrollFade } from "../../src/lib/scrollFade";
import { useStore } from "../../src/lib/store";
import { Screen } from "../../src/screens/Screen";
import { showList } from "../../src/state/demand";
import { settings } from "../../src/state/settings";
import { reportMatches, useSearchQuery } from "../../src/state/ui";
import { alertName, alerts, limitText, MAX_ALERTS, removeAlert, saveAlert, shownUnit, type Alert } from "../space/alerts";
import { Reading } from "../space/Picker";
import { formatValue, makerSources, sourceInfo, SOURCES, type SourceInfo } from "../space/sources";
import { lacking, latest, stateOf, unitOf, unsupported, useTelemetry } from "../space/telemetry";
import { shownRange, tidy, toShown, toStandard } from "../space/units";
import { cars, carTitle } from "./cars";
import { useModal } from "./useModal";

const canAlert = (source: SourceInfo) => source.kind === "number" && !source.states;

/** An alert's limit as it is typed, in the unit shown. */
const typedLimit = (alert: Alert) => tidy(toShown(alert.limit, alert.unit, shownUnit({ id: alert.source, unit: alert.unit })));

function Editor({ alert, close }: { alert: Alert | null; close: () => void }) {
  const [sourceId, setSource] = useState(alert?.source ?? "");
  const [above, setAbove] = useState(alert?.above ?? true);
  const source = sourceId ? sourceInfo(sourceId) : undefined;
  // For a maker reading of another car, what was saved with the alert.
  const standard = source?.unit ?? alert?.unit ?? "";
  const unit = sourceId ? shownUnit({ id: sourceId, unit: standard }) : "";
  const [limit, setLimit] = useState(alert ? String(typedLimit(alert)) : "");
  const currentCar = useStore(cars, (s) => s.current);
  const list = useStore(cars, (s) => s.list);
  const [car, setCar] = useState(alert?.car ?? "");
  const [query, setQuery] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const limitField = useRef<HTMLInputElement>(null);
  useModal(box, close);
  useEffect(() => (alert ? limitField : field).current?.focus(), []);
  useEffect(() => showList(), []);

  const missing = useStore(unsupported, (s) => s.ids);
  const { offered, common } = useStore(makerSources, (s) => s);
  const q = query.trim().toLowerCase();
  const readings = useMemo(
    () =>
      [...SOURCES, ...offered]
        .filter((one) => canAlert(one) && (!q || `${one.name} ${one.technical} ${one.category}`.toLowerCase().includes(q)))
        .sort((a, b) => Number(lacking(a.id) !== null) - Number(lacking(b.id) !== null)),
    [q, offered, common, missing],
  );
  useTelemetry(useMemo(() => readings.map((one) => one.id), [readings]));

  const typed = limit.trim() === "" ? NaN : Number(limit.trim().replace(",", "."));
  const ready = sourceId !== "" && Number.isFinite(typed);
  const usual = source ? shownRange(source, unit) : null;

  const save = () => {
    if (!ready) return;
    saveAlert({
      id: alert?.id ?? crypto.randomUUID(),
      source: sourceId,
      name: source?.name ?? alert?.name ?? sourceId,
      unit: standard,
      above,
      // Left as it was: not rounded again.
      limit: alert?.source === sourceId && typed === typedLimit(alert) ? alert.limit : toStandard(typed, standard, unit),
      car: car || null,
      on: alert?.on ?? true,
    });
    close();
  };

  return (
    <div className="pk-backdrop" onPointerDown={(event) => event.target === event.currentTarget && close()}>
      <div className="pk al-editor" ref={box} role="dialog" aria-modal="true" aria-label={alert ? "Edit alert" : "New alert"}>
        <div className="pk-head">
          <b>{alert ? "Edit alert" : "New alert"}</b>
          <button className="pk-close" onClick={close} aria-label="Close">
            <X size={15} />
          </button>
        </div>
        <div className="pk-main">
          <div className="pk-sources">
            <label className="pk-search">
              <Search size={14} />
              <input ref={field} value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search a name or PID, like 010C" aria-label="Search readings" />
            </label>
            <div className="pk-list fades" ref={scrollFade} role="radiogroup" aria-label="Reading">
              {readings.length === 0 && <div className="pk-none">Nothing matches that.</div>}
              {readings.map((one) => (
                <button
                  key={one.id}
                  role="radio"
                  aria-checked={sourceId === one.id}
                  className={"pk-source" + (sourceId === one.id ? " chosen" : "")}
                  onClick={() => {
                    if (sourceId !== one.id) setLimit("");
                    setSource(one.id);
                    limitField.current?.focus();
                  }}
                >
                  <span className="pk-name">{one.name}</span>
                  <Reading source={one} state={stateOf(one.id)} />
                </button>
              ))}
            </div>
          </div>
          <form
            className="al-form"
            id="alert-form"
            onSubmit={(event) => {
              event.preventDefault();
              save();
            }}
          >
            <b>{source?.name ?? alert?.name ?? "Pick a reading"}</b>
            <div>
              <span>Tell me when it goes</span>
              <span className="set-choice" role="radiogroup" aria-label="Direction">
                {[true, false].map((up) => (
                  <button key={String(up)} type="button" role="radio" aria-checked={above === up} className={above === up ? "on" : undefined} onClick={() => setAbove(up)}>
                    {up ? "Above" : "Below"}
                  </button>
                ))}
              </span>
            </div>
            <label>
              <span>Limit{unit && ` in ${unit}`}</span>
              <input
                ref={limitField}
                className="ws-field"
                inputMode="decimal"
                maxLength={12}
                value={limit}
                aria-invalid={limit.trim() !== "" && !Number.isFinite(typed)}
                onChange={(event) => setLimit(event.target.value)}
              />
              {usual && (
                <small>
                  Its scale runs from {usual[0].toLocaleString()} to {usual[1].toLocaleString()}
                </small>
              )}
            </label>
            <div>
              <span>For</span>
              <Select
                label="Car"
                options={[{ value: "", label: "Every car" }, ...list.map((one) => ({ value: one.id, label: carTitle(one) + (one.id === currentCar ? " (connected)" : "") }))]}
                value={car}
                onChange={setCar}
              />
            </div>
          </form>
        </div>
        <div className="pk-foot">
          <button className="btn" onClick={close}>
            Cancel
          </button>
          <button className="btn primary" type="submit" form="alert-form" disabled={!ready}>
            Save
          </button>
        </div>
      </div>
    </div>
  );
}

/** Its value at the moment, if it's being read. */
function Now({ alert }: { alert: Alert }) {
  useTelemetry([alert.source]);
  const over = useStore(alerts, (s) => s.over.has(alert.id));
  const source = sourceInfo(alert.source);
  const value = source && stateOf(alert.source).kind === "live" ? latest(alert.source) : null;
  return (
    <span className={"sp-row-meta" + (over ? " al-over" : "")}>{source && value !== null && `${formatValue(source, value, unitOf(alert.source))} ${unitOf(alert.source)}`}</span>
  );
}

export function AlertsPage() {
  const list = useStore(alerts, (s) => s.list);
  const known = useStore(cars, (s) => s.list);
  // The limits follow the units chosen there.
  useStore(settings, (s) => s.values.unitPreferences);
  const q = useSearchQuery("alerts");
  const shown = list.filter((alert) => alertName(alert).toUpperCase().includes(q));
  useEffect(() => reportMatches("alerts", shown.length), [shown.length, q]);
  const [editing, setEditing] = useState<Alert | "new" | null>(null);

  return (
    <Screen id="alerts">
      {editing && <Editor alert={editing === "new" ? null : editing} close={() => setEditing(null)} />}
      <div className="sp-page">
        <div className="sp-head caps">
          <div>
            <h1>Alerts</h1>
            <p>OBDium tells you when a reading passes your limit, whatever page is open</p>
          </div>
        </div>
        <div className="sp-toolbar">
          <button className="btn" onClick={() => setEditing("new")} disabled={list.length >= MAX_ALERTS}>
            <Plus size={15} />
            New alert
          </button>
        </div>
        <div className="sp-body fades" ref={scrollFade}>
          {shown.length === 0 ? (
            <div className="sp-note">{q ? "Nothing matches that." : "No alerts yet. They only work while OBDium is connected to your car."}</div>
          ) : (
            <div className="sp-rows">
              {shown.map((alert) => {
                const car = known.find((one) => one.id === alert.car);
                const what = `${alertName(alert)} ${limitText(alert)}`;
                return (
                  <div className={"sp-row sp-trash-row" + (alert.on ? "" : " al-off")} key={alert.id}>
                    <Switch ariaLabel={what} checked={alert.on} onChange={(on) => saveAlert({ ...alert, on })} />
                    <span className="sp-row-name">
                      <span className="sb-two">
                        <b title={what}>{what}</b>
                        <small>
                          {car ? carTitle(car) : alert.car ? "A car OBDium forgot" : "Every car"}
                        </small>
                      </span>
                    </span>
                    <Now alert={alert} />
                    <button className="btn icon" title="Edit" aria-label={`Edit ${what}`} onClick={() => setEditing(alert)}>
                      <Pencil size={14} />
                    </button>
                    <button className="btn icon" title="Delete" aria-label={`Delete ${what}`} onClick={() => removeAlert(alert.id)}>
                      <Trash2 size={14} />
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </Screen>
  );
}
