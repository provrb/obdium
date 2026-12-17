// An open Space: its widgets on the 12-column grid, and edit mode.
//
// Edit mode works on a copy. Every change goes on an undo stack; Done keeps
// the result, Cancel puts back the Space as it was when editing began.
// Dragging snaps to the grid and shows where the widget will land; what it
// lands on moves down. Keyboard: arrows move the selected widget, Shift +
// arrows resize it, Delete removes it, Ctrl Z / Ctrl Shift Z undo and redo.

import { Copy, Pencil, Plus, Redo2, Trash2, Undo2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useStore } from "../../src/lib/store";
import { connection } from "../../src/state/connection";
import { Screen } from "../../src/screens/Screen";
import { addNotification } from "../../src/state/notifications";
import { library, relativeTime, widgetCount, type WidgetKind } from "../shell/library";
import { nav } from "../shell/nav";
import { docs, MAX_WIDGETS, newWidgetId, saveWidgets, widgetsOf, type Widget } from "./document";
import { arrange, clampRect, COLUMNS, compact, firstFree, GAP, ROW_HEIGHT, rows, SIZES } from "./grid";
import { Picker, type PickerResult } from "./Picker";
import { sourceInfo } from "./sources";
import { demandOf, WidgetBody } from "./Widgets";

interface History {
  /** As it was when editing began, for Cancel. */
  base: Widget[];
  past: Widget[][];
  present: Widget[];
  future: Widget[][];
}

const KIND_NAMES: Record<WidgetKind, string> = {
  value: "Value",
  graph: "Graph",
  gauge: "Gauge",
  status: "Status",
  notes: "Notes",
  codes: "Trouble codes",
};

/** What most of the Space is waiting on, said once in the header instead
 *  of on every widget. */
function useLinkNote() {
  const link = useStore(connection, (s) => `${s.connected}|${s.vehicleQuiet}|${s.demo}`);
  const [connected, quiet, demo] = link.split("|").map((v) => v === "true");
  if (!connected) return { tone: "quiet", text: "Not connected · readings appear when you connect" };
  if (demo) return { tone: "good", text: "Demo mode · recorded replies, not your car" };
  if (quiet) return { tone: "warn", text: "Adapter connected · vehicle not answering" };
  return null;
}

/** Requests a second needed to keep every reading at its normal rate. */
function requestsPerSecond(widgets: Widget[]) {
  return demandOf(widgets).reduce((sum, id) => sum + 1000 / (sourceInfo(id)?.interval ?? 1000), 0);
}

export function SpaceView() {
  const id = useStore(nav, (s) => s.openSpace);
  const space = useStore(library, (s) => s.spaces.find((entry) => entry.id === id));
  // Re-read the document when it's saved.
  useStore(docs, (s) => (id ? s.bySpace.get(id) : undefined));
  const saved = useMemo(() => (space ? widgetsOf(space) : []), [space]);

  const [history, setHistory] = useState<History | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [picker, setPicker] = useState<{ mode: "add" } | { mode: "change"; widget: Widget } | null>(null);
  const editing = history !== null;
  const widgets = history?.present ?? saved;
  const note = useLinkNote();

  // Leaving the Space ends editing without saving, like Cancel.
  useEffect(() => {
    setHistory(null);
    setSelected(null);
    setPicker(null);
  }, [id]);

  const change = useCallback((next: Widget[]) => {
    setHistory((h) => (h ? { ...h, past: [...h.past, h.present].slice(-100), present: next, future: [] } : h));
  }, []);
  const undo = () => setHistory((h) => (h && h.past.length ? { ...h, past: h.past.slice(0, -1), present: h.past[h.past.length - 1], future: [h.present, ...h.future] } : h));
  const redo = () => setHistory((h) => (h && h.future.length ? { ...h, past: [...h.past, h.present], present: h.future[0], future: h.future.slice(1) } : h));

  const startEditing = () => setHistory({ base: saved, past: [], present: saved, future: [] });
  const cancel = () => {
    setHistory(null);
    setSelected(null);
  };
  const done = () => {
    if (space && history && history.present !== history.base) {
      saveWidgets(space.id, history.present);
      addNotification("SPACE SAVED", "Prototype only: kept until you reload, nothing on disk changed.");
    }
    cancel();
  };

  const remove = (widgetId: string) => {
    change(compact(widgets.filter((w) => w.id !== widgetId)));
    if (selected === widgetId) setSelected(null);
  };
  const duplicate = (widget: Widget) => {
    if (widgets.length >= MAX_WIDGETS) return;
    const copy = { ...widget, id: newWidgetId(), ...firstFree(widgets, widget) };
    change([...widgets, copy]);
    setSelected(copy.id);
  };

  const pick = (result: PickerResult) => {
    if (!picker) return;
    if (picker.mode === "change") {
      change(widgets.map((w) => (w.id === picker.widget.id ? { ...w, bindings: result.bindings, label: undefined } : w)));
    } else if (widgets.length < MAX_WIDGETS) {
      const size = SIZES[result.kind].default;
      const added: Widget = {
        id: newWidgetId(),
        kind: result.kind,
        ...size,
        ...firstFree(widgets, size),
        bindings: result.bindings,
        text: result.kind === "notes" ? "" : undefined,
        window: result.kind === "graph" ? 60 : undefined,
      };
      change([...widgets, added]);
      setSelected(added.id);
    }
    setPicker(null);
  };

  // A widget just added or moved by keyboard stays in view.
  useEffect(() => {
    if (selected) document.querySelector(`#space [data-id="${selected}"]`)?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [selected, widgets]);

  // Keyboard, in edit mode only, and never while typing in a field.
  useEffect(() => {
    if (!editing) return;
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      if (picker || target.closest("input, textarea, select, [contenteditable]")) return;
      const mod = event.ctrlKey || event.metaKey;
      if (mod && event.key.toLowerCase() === "z") {
        event.preventDefault();
        if (event.shiftKey) redo();
        else undo();
        return;
      }
      if (mod && event.key.toLowerCase() === "y") {
        event.preventDefault();
        redo();
        return;
      }
      if (event.key === "Escape") {
        if (selected) setSelected(null);
        return;
      }
      const item = widgets.find((w) => w.id === selected);
      if (!item) return;
      if (event.key === "Delete" || event.key === "Backspace") {
        event.preventDefault();
        remove(item.id);
        return;
      }
      const step: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
      const move = step[event.key];
      if (!move) return;
      event.preventDefault();
      const [dx, dy] = move;
      change(
        event.shiftKey
          ? arrange(widgets, item.id, { w: item.w + dx, h: item.h + dy })
          : arrange(widgets, item.id, { x: item.x + dx, y: item.y + dy }, dy >= 0 ? false : true),
      );
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  if (!space) {
    return (
      <Screen id="space">
        <div className="sp-page" />
      </Screen>
    );
  }

  const rate = requestsPerSecond(widgets);
  const readings = demandOf(widgets).length;

  return (
    <Screen id="space">
      <div className={"sp-page" + (editing ? " editing" : "")}>
        <div className="sp-head">
          <div>
            <h1>{space.name}</h1>
            <p>
              {widgetCount(widgets)} · edited {relativeTime(space.updatedAt)}
              {space.pinned && " · pinned"}
            </p>
          </div>
        </div>
        <div className="sp-toolbar">
          {editing ? (
            <>
              <button className="btn primary" onClick={() => setPicker({ mode: "add" })} disabled={widgets.length >= MAX_WIDGETS}>
                <Plus size={15} />
                Add widget
              </button>
              <button className="btn icon" onClick={undo} disabled={!history.past.length} title="Undo (Ctrl Z)" aria-label="Undo">
                <Undo2 size={15} />
              </button>
              <button className="btn icon" onClick={redo} disabled={!history.future.length} title="Redo (Ctrl Shift Z)" aria-label="Redo">
                <Redo2 size={15} />
              </button>
              <span className="sp-budget" title="Readings this Space asks for, and the requests a second that takes at their normal rate">
                {readings} {readings === 1 ? "reading" : "readings"} · about {Math.round(rate)} requests a second
              </span>
              <span className="sp-toolbar-end">
                <button className="btn" onClick={cancel}>
                  Cancel
                </button>
                <button className="btn primary" onClick={done}>
                  Done
                </button>
              </span>
            </>
          ) : (
            <>
              <button className="btn" onClick={startEditing}>
                <Pencil size={14} />
                Edit
              </button>
              {note && (
                <span className={`sp-link ${note.tone}`}>
                  <i />
                  {note.text}
                </span>
              )}
            </>
          )}
        </div>
        <div className="sp-body">
          {widgets.length === 0 ? (
            <div className="sp-empty">
              <b>This Space is empty</b>
              <span>Add a reading, a graph or your notes.</span>
              <button
                className="btn primary"
                onClick={() => {
                  if (!editing) startEditing();
                  setPicker({ mode: "add" });
                }}
              >
                <Plus size={15} />
                Add widget
              </button>
            </div>
          ) : (
            <Canvas
              widgets={widgets}
              editing={editing}
              selected={selected}
              onSelect={setSelected}
              onChange={change}
              onRemove={remove}
              onDuplicate={duplicate}
              onConfigure={(widget) => setPicker({ mode: "change", widget })}
              // Outside edit mode these save straight away: they're settings
              // of a widget, not the layout.
              onQuiet={(next) => !editing && saveWidgets(space.id, next, false)}
            />
          )}
        </div>
      </div>
      {picker && <Picker mode={picker.mode} widget={picker.mode === "change" ? picker.widget : undefined} onPick={pick} onClose={() => setPicker(null)} />}
    </Screen>
  );
}

interface Drag {
  id: string;
  mode: "move" | "resize";
  startX: number;
  startY: number;
  base: Widget[];
  origin: Widget;
}

function Canvas({
  widgets,
  editing,
  selected,
  onSelect,
  onChange,
  onRemove,
  onDuplicate,
  onConfigure,
  onQuiet,
}: {
  widgets: Widget[];
  editing: boolean;
  selected: string | null;
  onSelect: (id: string | null) => void;
  onChange: (widgets: Widget[]) => void;
  onRemove: (id: string) => void;
  onDuplicate: (widget: Widget) => void;
  onConfigure: (widget: Widget) => void;
  onQuiet: (widgets: Widget[]) => void;
}) {
  const canvas = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [preview, setPreview] = useState<Widget[] | null>(null);
  const shown = preview ?? widgets;

  const cell = () => {
    const width = canvas.current?.clientWidth ?? 960;
    return { x: (width - GAP * (COLUMNS - 1)) / COLUMNS + GAP, y: ROW_HEIGHT + GAP };
  };

  const begin = (event: React.PointerEvent, widget: Widget, mode: Drag["mode"]) => {
    if (!editing || event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    onSelect(widget.id);
    try {
      (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    } catch {
      // Not an active pointer (a synthetic event): dragging still works
      // while the pointer stays over the canvas.
    }
    setDrag({ id: widget.id, mode, startX: event.clientX, startY: event.clientY, base: widgets, origin: widget });
  };

  const move = (event: React.PointerEvent) => {
    if (!drag) return;
    const size = cell();
    const dx = Math.round((event.clientX - drag.startX) / size.x);
    const dy = Math.round((event.clientY - drag.startY) / size.y);
    const { origin } = drag;
    const next =
      drag.mode === "move"
        ? arrange(drag.base, drag.id, { x: origin.x + dx, y: origin.y + dy }, false)
        : arrange(drag.base, drag.id, { w: origin.w + dx, h: origin.h + dy }, false);
    setPreview(next);
  };

  const end = () => {
    if (!drag) return;
    if (preview) {
      const target = preview.find((w) => w.id === drag.id)!;
      const changed = target.x !== drag.origin.x || target.y !== drag.origin.y || target.w !== drag.origin.w || target.h !== drag.origin.h;
      if (changed) onChange(arrange(drag.base, drag.id, { x: target.x, y: target.y, w: target.w, h: target.h }));
    }
    setDrag(null);
    setPreview(null);
  };

  const height = rows(shown) + (editing ? 3 : 0);
  const quietChange = (widgetId: string, patch: Partial<Widget>) => onQuiet(widgets.map((w) => (w.id === widgetId ? { ...w, ...patch } : w)));

  return (
    <div
      ref={canvas}
      className={"sp-canvas" + (editing ? " editing" : "") + (drag ? " dragging" : "")}
      style={{ gridTemplateRows: `repeat(${Math.max(height, 1)}, ${ROW_HEIGHT}px)` }}
      onPointerDown={(event) => event.target === event.currentTarget && onSelect(null)}
      onPointerMove={move}
      onPointerUp={end}
      onPointerCancel={end}
    >
      {editing && (
        <div className="sp-guides" aria-hidden="true">
          {Array.from({ length: COLUMNS }, (_, i) => (
            <i key={i} />
          ))}
        </div>
      )}
      {shown.map((widget) => {
        const isDragged = drag?.id === widget.id;
        const settled = clampRect(widget);
        return (
          <div
            key={widget.id}
            className={"wd" + (editing ? " editable" : "") + (selected === widget.id ? " selected" : "") + (isDragged ? " dragged" : "")}
            style={{ gridColumn: `${settled.x + 1} / span ${settled.w}`, gridRow: `${settled.y + 1} / span ${settled.h}` }}
            data-kind={widget.kind}
            data-id={widget.id}
            onPointerDown={(event) => {
              if (!editing) return;
              const target = event.target as HTMLElement;
              if (target.closest("button, textarea, input, .wd-resize")) return;
              begin(event, widget, "move");
            }}
            aria-label={editing ? `${KIND_NAMES[widget.kind]} widget, ${settled.w} by ${settled.h}` : undefined}
          >
            <WidgetBody
              widget={widget}
              onWindow={(seconds) => (editing ? onChange(widgets.map((w) => (w.id === widget.id ? { ...w, window: seconds } : w))) : quietChange(widget.id, { window: seconds }))}
              onText={editing ? undefined : (text) => quietChange(widget.id, { text: text.slice(0, 20000) })}
            />
            {editing && (
              <>
                <div className="wd-tools">
                  {widget.kind !== "notes" && widget.kind !== "codes" && (
                    <button onClick={() => onConfigure(widget)} title="Change reading" aria-label="Change reading">
                      <Pencil size={13} />
                    </button>
                  )}
                  <button onClick={() => onDuplicate(widget)} title="Duplicate" aria-label="Duplicate">
                    <Copy size={13} />
                  </button>
                  <button onClick={() => onRemove(widget.id)} title="Remove (Delete)" aria-label="Remove">
                    <Trash2 size={13} />
                  </button>
                </div>
                <span className="wd-resize" onPointerDown={(event) => begin(event, widget, "resize")} title="Resize (Shift + arrows)" />
              </>
            )}
          </div>
        );
      })}
    </div>
  );
}
