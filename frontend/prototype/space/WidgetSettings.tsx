// What can be changed about one widget: its title, what it reads, and the
// few settings its kind has. Opened from a widget while editing the layout.

import { useState, type ReactNode } from "react";
import { Select } from "../../src/components/Select";
import { Switch } from "../../src/components/Switch";
import { Dialog } from "../shell/Dialog";
import type { Widget } from "./document";
import { decimalsOf, sourceInfo } from "./sources";
import { unitOf } from "./telemetry";
import { shownRange, toStandard } from "./units";
import { WINDOW_OPTIONS } from "./graph";
import { hasReading, KIND_NAMES, widgetTitle } from "./Widgets";

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="ws-row">
      <span className="ws-text">
        {label}
        {hint && <small>{hint}</small>}
      </span>
      {children}
    </div>
  );
}

const number = (text: string) => (text.trim() === "" ? null : Number(text.trim().replace(",", ".")));

export function WidgetSettings({
  widget,
  onSave,
  onChangeReading,
  onClose,
}: {
  widget: Widget;
  onSave: (widget: Widget) => void;
  /** Keeps what was set here, then goes to the list of readings. */
  onChangeReading: (widget: Widget) => void;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState(widget);
  const set = (patch: Partial<Widget>) => setDraft((current) => ({ ...current, ...patch }));

  const source = widget.bindings.length ? sourceInfo(widget.bindings[0]) : undefined;
  const unit = source ? unitOf(source.id) : "";
  const ranged = (widget.kind === "gauge" || widget.kind === "bar") && !!source;
  const usual = source ? shownRange(source, unit) : [0, 0];
  const start = source ? shownRange(source, unit, widget) : [0, 0];
  const [low, setLow] = useState(String(start[0]));
  const [high, setHigh] = useState(String(start[1]));
  const ends = [number(low), number(high)];
  const badRange = ranged && !(ends[0] !== null && ends[1] !== null && Number.isFinite(ends[0]) && Number.isFinite(ends[1]) && ends[0] < ends[1]);

  const finished = (): Widget => {
    if (!ranged || !source || badRange) return draft;
    // Left as they were: nothing is rounded again.
    if (Number(ends[0]) === start[0] && Number(ends[1]) === start[1]) return draft;
    if (ends[0] === usual[0] && ends[1] === usual[1]) return { ...draft, min: undefined, max: undefined };
    return { ...draft, min: toStandard(ends[0]!, source.unit, unit), max: toStandard(ends[1]!, source.unit, unit) };
  };

  const names = widget.bindings.map((id) => sourceInfo(id)?.name ?? id);
  const decimals = source && !source.states ? decimalsOf(source, unit) : 0;

  return (
    <Dialog title={`${KIND_NAMES[widget.kind]} settings`} close={onClose}>
      <form
        className="ws"
        id="widget-settings"
        onSubmit={(event) => {
          event.preventDefault();
          if (!badRange) onSave(finished());
        }}
      >
        <Row label="Title">
          <input
            className="ws-field"
            aria-label="Title"
            data-focus
            maxLength={80}
            value={draft.label ?? ""}
            placeholder={widgetTitle({ ...widget, label: undefined })}
            onChange={(event) => set({ label: event.target.value || undefined })}
          />
        </Row>
        {hasReading(widget.kind) && (
          <Row label={names.length > 1 && (widget.kind === "graph" || widget.kind === "list") ? "Readings" : "Reading"} hint={widget.kind === "graph" || widget.kind === "list" ? names.join(", ") : names[0]}>
            <button type="button" className="btn" disabled={badRange} onClick={() => onChangeReading(finished())}>
              Change
            </button>
          </Row>
        )}
        {ranged && (
          <Row label="Range" hint={`Usually ${usual[0].toLocaleString()} to ${usual[1].toLocaleString()}${unit && ` ${unit}`}`}>
            <span className="ws-range">
              <input className="ws-field" aria-label="Lowest" aria-invalid={badRange} inputMode="decimal" maxLength={12} value={low} onChange={(event) => setLow(event.target.value)} />
              to
              <input className="ws-field" aria-label="Highest" aria-invalid={badRange} inputMode="decimal" maxLength={12} value={high} onChange={(event) => setHigh(event.target.value)} />
            </span>
          </Row>
        )}
        {badRange && (
          <p className="ws-problem" role="alert">
            Enter two numbers, lowest first.
          </p>
        )}
        {(widget.kind === "value" || ranged) && decimals > 0 && (
          <Row label="Decimals">
            <span className="set-choice" role="radiogroup" aria-label="Decimals">
              {Array.from({ length: decimals + 1 }, (_, i) => i).map((count) => {
                const on = Math.min(draft.precision ?? decimals, decimals) === count;
                return (
                  <button key={count} type="button" role="radio" aria-checked={on} className={on ? "on" : undefined} onClick={() => set({ precision: count === decimals ? undefined : count })}>
                    {count}
                  </button>
                );
              })}
            </span>
          </Row>
        )}
        {widget.kind === "value" && !source?.states && (
          <Row label="Lowest and highest" hint="Since the Space was opened.">
            <Switch ariaLabel="Lowest and highest" checked={draft.extremes !== false} onChange={(on) => set({ extremes: on ? undefined : false })} />
          </Row>
        )}
        {widget.kind === "graph" && (
          <Row label="History">
            <Select label="History" options={WINDOW_OPTIONS(draft.window ?? 60)} value={String(draft.window ?? 60)} onChange={(value) => set({ window: Number(value) })} />
          </Row>
        )}
        {widget.kind === "notes" && (
          <Row label="Include when exporting" hint="Off: the notes are left out of the file.">
            <Switch ariaLabel="Include when exporting" checked={draft.shared === true} onChange={(on) => set({ shared: on })} />
          </Row>
        )}
        {widget.kind === "vehicle" && (
          <Row label="Show the VIN" hint="It is never saved in the Space.">
            <Switch ariaLabel="Show the VIN" checked={draft.vin !== false} onChange={(on) => set({ vin: on ? undefined : false })} />
          </Row>
        )}
      </form>
      <footer>
        <button className="btn" onClick={onClose}>
          Cancel
        </button>
        <button className="btn primary" type="submit" form="widget-settings" disabled={badRange}>
          Save
        </button>
      </footer>
    </Dialog>
  );
}
