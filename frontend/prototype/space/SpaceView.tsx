// An open Space: its widgets on the 12-column grid, and edit mode.
//
// Edit mode works on a copy. Every change goes on an undo stack; Done keeps
// the result, Cancel puts back the Space as it was when editing began.
// Dragging previews free placements and swaps. Arrow keys move, Shift +
// arrows resize it, Enter opens its settings, Delete removes it, Ctrl Z /
// Ctrl Shift Z undo and redo. What the keyboard did is also said aloud.

import { Copy, Download, Pencil, Plus, Redo2, SlidersHorizontal, Trash2, Undo2 } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Dialog } from "../shell/Dialog";
import { scrollFade } from "../../src/lib/scrollFade";
import { useStore } from "../../src/lib/store";
import { connection } from "../../src/state/connection";
import { Screen } from "../../src/screens/Screen";
import { library, relativeTime, TEMPLATES, widgetCount, type Template } from "../shell/library";
import { TemplateCard } from "../shell/Pages";
import { nav } from "../shell/nav";
import { RenameField, SpaceMenu } from "../shell/SpaceMenu";
import { ExportSpace } from "../shell/Transfer";
import { loadDocument, MAX_WIDGETS, newWidgetId, renameSpace, saveWidgets, useSpaceDocument, type Widget } from "./document";
import { arrange, besides, clampRect, COLUMNS, firstFree, GAP, NARROW, NARROW_COLUMNS, place, reflow, ROW_HEIGHT, rows, SIZES } from "./grid";
import { Picker, type PickerResult } from "./Picker";
import * as api from "../../src/spaces/api";
import { onScreen } from "../../src/state/demand";
import { templateWidgets } from "./templates";
import { player } from "./recordings";
import { makerSources, sourceInfo } from "./sources";
import { unsupported } from "./telemetry";
import { demandOf, KIND_NAMES, WidgetBody, widgetTitle } from "./Widgets";
import { WidgetSettings } from "./WidgetSettings";

interface History {
  /** As it was when editing began, for Cancel. */
  base: Widget[];
  past: Widget[][];
  present: Widget[];
  future: Widget[][];
}

/** What most of the Space is waiting on, said once in the header instead
 *  of on every widget. */
function useLinkNote() {
  const link = useStore(connection, (s) => `${s.connected}|${s.vehicleQuiet}|${s.demo}`);
  const [connected, quiet, demo] = link.split("|").map((v) => v === "true");
  const playing = useStore(player, (s) => s.open !== null);
  // The bar along the bottom says these.
  if (playing || demo) return null;
  if (!connected) return { tone: "quiet", text: "Not connected · connect to your car to see readings" };
  if (quiet) return { tone: "warn", text: "Adapter connected · the car is not answering" };
  return null;
}

/** Requests a second needed to keep every reading at its normal rate. */
function requestsPerSecond(widgets: Widget[]) {
  return demandOf(widgets).reduce((sum, id) => sum + 1000 / (sourceInfo(id)?.interval ?? 1000), 0);
}

export function SpaceView() {
  const id = useStore(nav, (s) => s.openSpace);
  const space = useStore(library, (s) => s.spaces.find((entry) => entry.id === id));
  const loaded = useSpaceDocument(space ? space.id : null);
  const saved = useMemo(() => (loaded?.status === "ready" ? loaded.widgets : []), [loaded]);
  const readOnly = !!space?.readOnly || (loaded?.status === "ready" && loaded.readOnly);
  const [saving, setSaving] = useState(false);

  const [history, setHistory] = useState<History | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [picker, setPicker] = useState<{ mode: "add" } | { mode: "change"; widget: Widget } | null>(null);
  const [configuring, setConfiguring] = useState<Widget | null>(null);
  /** For screen readers: what the last keyboard edit did. */
  const [said, say] = useState("");
  const editing = history !== null;
  const widgets = history?.present ?? saved;
  const note = useLinkNote();
  // A Space just made opens with its name ready to type, as a new document
  // does in Notion or Google Docs.
  const [renaming, setRenaming] = useState(false);
  const [exporting, setExporting] = useState(false);

  useEffect(() => {
    if (!editing || !id) return;
    void api.editing(id).catch(() => {});
    return () => void api.editing(null).catch(() => {});
  }, [editing, id]);

  const leaving = useStore(nav, s => s.leaving);
  const dirty = !!history && history.present !== history.base;
  useStore(unsupported, s => s.ids);
  useStore(makerSources, s => s.offered);
  const demand = space ? JSON.stringify(demandOf(widgets)) : "";
  useEffect(() => {
    onScreen.set({ space: demand ? JSON.parse(demand) : [] });
  }, [demand]);
  useLayoutEffect(() => {
    nav.set({ dirty, saving });
    if (!dirty && !saving) return;
    const warn = (event: BeforeUnloadEvent) => { event.preventDefault(); event.returnValue = true; };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [dirty, saving]);
  useEffect(() => {
    setHistory(null);
    setSelected(null);
    setPicker(null);
    setConfiguring(null);
    const fresh = nav.get().fresh === id;
    setRenaming(fresh);
    if (fresh) nav.set({ fresh: null });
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
  // Done saves; if the save is refused, editing carries on with nothing
  // lost (unless the Space changed elsewhere: then it has been reloaded).
  const done = async () => {
    if (space && history && history.present !== history.base) {
      setSaving(true);
      const result = await saveWidgets(space.id, history.present);
      setSaving(false);
      if (result === "failed") return;
    }
    cancel();
    if (leaving) {
      nav.set({ leaving: null, dirty: false, saving: false });
      leaving();
    }
  };

  const remove = (widgetId: string) => {
    const gone = widgets.find((w) => w.id === widgetId);
    change(widgets.filter((w) => w.id !== widgetId));
    if (gone) say(`${widgetTitle(gone)} removed`);
    if (selected === widgetId) setSelected(null);
  };
  const duplicate = (widget: Widget) => {
    if (widgets.length >= MAX_WIDGETS) return;
    // Beside the original when its row has room, otherwise just below.
    const copy = { ...widget, id: newWidgetId(), ...besides(widgets, widget) };
    change([...widgets, copy]);
    setSelected(copy.id);
  };

  const pick = (result: PickerResult) => {
    if (!picker) return;
    if (picker.mode === "change") {
      change(widgets.map((w) => (w.id === picker.widget.id ? (w.kind === "graph" || w.kind === "list"
              ? { ...w, bindings: result.bindings }
              : // The rest was set for the old reading.
                { ...w, bindings: result.bindings, label: undefined, min: undefined, max: undefined, precision: undefined }) : w)));
    } else if (result.separate && result.bindings.length > 1) {
      // A graph for each reading, placed one after another.
      const size = SIZES.graph.default;
      const added: Widget[] = [];
      for (const binding of result.bindings.slice(0, MAX_WIDGETS - widgets.length)) {
        added.push({ id: newWidgetId(), kind: "graph", ...size, ...firstFree([...widgets, ...added], size), bindings: [binding], window: 60 });
      }
      change([...widgets, ...added]);
      setSelected(added[0]?.id ?? null);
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
    if (selected && !document.querySelector(".sp-canvas.dragging")) document.querySelector(`#space [data-id="${selected}"]`)?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [widgets]);

  // Keyboard, in edit mode only, and never while typing in a field.
  useEffect(() => {
    if (!editing) return;
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      if (leaving || saving || picker || configuring || target.closest("input, textarea, [contenteditable], [role=combobox], [role=menu]")) return;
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
      if (event.key === "Enter") {
        if (target.closest("button")) return;
        event.preventDefault();
        if (item.kind !== "unknown") setConfiguring(item);
        return;
      }
      const step: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
      const move = step[event.key];
      if (!move) return;
      event.preventDefault();
      const [dx, dy] = move;
      const next = event.shiftKey
        ? arrange(widgets, item.id, { w: Math.min(COLUMNS - item.x, item.w + dx), h: item.h + dy })
        : arrange(widgets, item.id, { x: item.x + dx, y: item.y + dy });
      const now = next.find((w) => w.id === item.id)!;
      change(next);
      say(event.shiftKey ? `${now.w} columns by ${now.h} rows` : `Column ${now.x + 1}, row ${now.y + 1}`);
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
      {exporting && <ExportSpace space={space} close={() => setExporting(false)} />}
      {leaving && <Dialog title="Save your layout?" close={() => nav.set({ leaving: null })}>
        <p>You have unsaved changes in {space.name}.</p>
        <footer>
          <button className="btn" disabled={saving} onClick={() => nav.set({ leaving: null })}>Stay</button>
          <button className="btn" disabled={saving} onClick={() => {
            cancel();
            nav.set({ leaving: null, dirty: false });
            leaving();
          }}>Discard</button>
          <button className="btn primary" disabled={saving} onClick={() => void done()}>Save and leave</button>
        </footer>
      </Dialog>}
      <div className={"sp-page" + (editing ? " editing" : "")}>
        <div className="sp-head">
          <div className="sp-head-text">
            {renaming ? (
              <RenameField
                className="sp-title-field"
                name={space.name}
                onDone={(name) => {
                  setRenaming(false);
                  if (name !== null && name.trim() && name.trim() !== space.name) void renameSpace(space.id, name.trim());
                }}
              />
            ) : (
              <h1>
                <button className="sp-title" onClick={() => !readOnly && setRenaming(true)} disabled={readOnly} title={readOnly ? undefined : "Rename"}>
                  {space.name}
                </button>
              </h1>
            )}
            <p>
              {widgetCount(widgets)} · edited {relativeTime(space.updatedAt)}
              {space.pinned && " · pinned"}
            </p>
          </div>
        </div>
        <div className="sp-toolbar">
          {editing ? (
            <>
              <button className="btn" onClick={() => setPicker({ mode: "add" })} disabled={widgets.length >= MAX_WIDGETS}>
                <Plus size={15} />
                Add widget
              </button>
              <span className="sp-divider" aria-hidden="true" />
              <button className="btn icon" onClick={undo} disabled={!history.past.length} title="Undo (Ctrl Z)" aria-label="Undo">
                <Undo2 size={15} />
              </button>
              <button className="btn icon" onClick={redo} disabled={!history.future.length} title="Redo (Ctrl Shift Z)" aria-label="Redo">
                <Redo2 size={15} />
              </button>
              <span className="sp-budget" title="Readings this Space uses, and the requests they need">
                {readings} {readings === 1 ? "reading" : "readings"} · about {Math.round(rate)} requests a second
              </span>
              <span className="sp-toolbar-end">
                <button className="btn" onClick={cancel}>
                  Cancel
                </button>
                <button className="btn primary" onClick={() => void done()} disabled={saving}>
                  {saving ? "Saving" : "Done"}
                </button>
              </span>
            </>
          ) : (
            <>
              {readOnly ? (
                <span className="sp-link warn" title="Made in a newer OBDium. You can view it but not edit it.">
                  Made by a newer OBDium · read only
                </span>
              ) : (
                widgets.length > 0 && (
                  <button className="btn" onClick={startEditing} disabled={loaded?.status !== "ready"}>
                    <Pencil size={14} />
                    Edit layout
                  </button>
                )
              )}
              <button className="btn" onClick={() => setExporting(true)} disabled={loaded?.status !== "ready"} title="Save this Space as a file to share">
                <Download size={14} />
                Export
              </button>
              <SpaceMenu space={space} onRename={() => setRenaming(true)} />
              {note && (
                <span className={`sp-link ${note.tone}`}>
                  {note.text}
                </span>
              )}
            </>
          )}
        </div>
        <div className="sp-body fades" ref={scrollFade}>
          {loaded?.status === "error" ? (
            <div className="sp-empty">
              <b>Couldn't open this Space</b>
              <span>{loaded.message}</span>
              <button className="btn" onClick={() => void loadDocument(space.id)}>
                Try again
              </button>
            </div>
          ) : loaded?.status !== "ready" ? null : widgets.length === 0 ? (
            <EmptySpace
              editing={editing}
              readOnly={readOnly}
              onAdd={() => {
                startEditing();
                setPicker({ mode: "add" });
              }}
              onTemplate={(template) => {
                // Fills this Space from the template; an untitled Space
                // takes the template's name too.
                void saveWidgets(space.id, templateWidgets(template.name, template.layout));
                if (space.name === "Untitled Space") void renameSpace(space.id, template.name);
              }}
            />
          ) : (
            <Canvas
              key={space.id}
              widgets={widgets}
              editing={editing}
              selected={selected}
              onSelect={setSelected}
              onChange={change}
              onRemove={remove}
              onDuplicate={duplicate}
              onConfigure={setConfiguring}
              // Outside edit mode these save straight away: they're settings
              // of a widget, not the layout.
              onQuiet={editing || readOnly ? undefined : (next) => void saveWidgets(space.id, next)}
            />
          )}
        </div>
      </div>
      <div className="sr-only" role="status">
        {editing ? said : ""}
      </div>
      {configuring && (
        <WidgetSettings
          widget={configuring}
          onClose={() => setConfiguring(null)}
          onSave={(next) => {
            change(widgets.map((w) => (w.id === next.id ? next : w)));
            setConfiguring(null);
          }}
          onChangeReading={(next) => {
            if (JSON.stringify(next) !== JSON.stringify(configuring)) change(widgets.map((w) => (w.id === next.id ? next : w)));
            setConfiguring(null);
            setPicker({ mode: "change", widget: next });
          }}
        />
      )}
      {picker && <Picker mode={picker.mode} widget={picker.mode === "change" ? picker.widget : undefined} onPick={pick} onClose={() => setPicker(null)} />}
    </Screen>
  );
}

/** A Space with nothing in it: what goes in one, how to add the first
 *  widget, and the templates to start from instead. */
function EmptySpace({ editing, readOnly, onAdd, onTemplate }: { editing: boolean; readOnly: boolean; onAdd: () => void; onTemplate: (template: Template) => void }) {
  return (
    <div className="sp-start">
      <div className="sp-start-intro">
        <b>Build this Space</b>
        <span>Add readings, graphs, gauges and notes. Drag them where you want them.</span>
        {editing ? (
          <span className="sp-start-hint">Use Add widget to start.</span>
        ) : (
          !readOnly && (
            <button className="btn primary" onClick={onAdd}>
              <Plus size={15} />
              Add widget
            </button>
          )
        )}
      </div>
      {!editing && !readOnly && (
        <>
          <h2>Or start from a template</h2>
          <div className="sp-grid">
            {TEMPLATES.filter((template) => template.layout.length > 0).map((template) => (
              <TemplateCard key={template.id} template={template} onPick={onTemplate} />
            ))}
          </div>
        </>
      )}
    </div>
  );
}

interface Drag {
  pointerId: number;
  startX: number;
  startY: number;
  id: string;
  mode: "move" | "resize";
  base: Widget[];
  origin: Widget;
  /** Moving: where in the widget it was picked up. Resizing: how far the
   *  pointer is from the widget's bottom-right corner. In pixels. */
  grabX: number;
  grabY: number;
}

/** Pixels from the pointer to the edge of the scrolling area at which it
 *  starts scrolling, and the fastest it scrolls, per frame. */
const EDGE = 56;
const MAX_SCROLL = 10;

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
  onQuiet?: (widgets: Widget[]) => void;
}) {
  const canvas = useRef<HTMLDivElement>(null);
  const pending = useRef<Drag | null>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [preview, setPreview] = useState<Widget[] | null>(null);
  const positions = useRef(new Map<string, { x: number; y: number }>());
  const pointer = useRef({ x: 0, y: 0 });
  const lastCell = useRef("");
  /** The preview, readable when the drag ends. */
  const landing = useRef<Widget[] | null>(null);
  // Too narrow for twelve columns: two, in reading order. Editing always
  // shows the real grid, and scrolls sideways if it has to.
  const [narrow, setNarrow] = useState(false);
  useLayoutEffect(() => {
    const body = canvas.current?.closest(".sp-body");
    if (!body) return;
    const observer = new ResizeObserver(([entry]) => setNarrow(entry.contentRect.width < NARROW));
    observer.observe(body);
    return () => observer.disconnect();
  }, []);
  const stacked = narrow && !editing;
  const columns = stacked ? NARROW_COLUMNS : COLUMNS;
  const shown = preview ?? widgets;
  const at = useMemo(() => new Map((stacked ? reflow(shown.map(clampRect)) : shown.map(clampRect)).map((w) => [w.id, w])), [shown, stacked]);
  // Tab and screen readers follow the layout, not the order widgets were
  // added in. While editing the order stays put, so nothing loses focus.
  const inReadingOrder = editing ? shown : [...shown].sort((a, b) => a.y - b.y || a.x - b.x);

  const cell = () => {
    const width = canvas.current?.clientWidth ?? 960;
    return { x: (width - GAP * (COLUMNS - 1)) / COLUMNS + GAP, y: ROW_HEIGHT + GAP };
  };

  const begin = (event: React.PointerEvent, widget: Widget, mode: Drag["mode"]) => {
    if (!editing || !event.isPrimary || event.button !== 0 || drag) return;
    event.preventDefault();
    event.stopPropagation();
    onSelect(widget.id);
    const card = (event.currentTarget as HTMLElement).closest<HTMLElement>(".wd")!;
    // So Enter and the arrows go to this widget, not the last button used.
    card.focus({ preventScroll: true });
    const box = card.getBoundingClientRect();
    const grabX = mode === "move" ? event.clientX - box.left : box.right - event.clientX;
    const grabY = mode === "move" ? event.clientY - box.top : box.bottom - event.clientY;
    pointer.current = { x: event.clientX, y: event.clientY };
    lastCell.current = "";
    canvas.current!.setPointerCapture(event.pointerId);
    pending.current = { id: widget.id, mode, base: widgets, origin: widget, grabX, grabY,
      pointerId: event.pointerId, startX: event.clientX, startY: event.clientY };
  };

  // Everything is measured against the canvas as it is now, so scrolling
  // mid-drag (by wheel or at the edges) keeps the widget under the pointer.
  const update = useCallback(() => {
    if (!drag || !canvas.current) return;
    const root = canvas.current;
    const box = root.getBoundingClientRect();
    const size = cell();
    const { x: px, y: py } = pointer.current;
    let key: string;
    let next: () => Widget[];
    if (drag.mode === "move") {
      const left = px - box.left - drag.grabX;
      const top = py - box.top - drag.grabY;
      // Only the floating card follows sub-cell motion. Keep the plots
      // and the other widgets out of the pointer-move render path.
      const xPx = Math.max(0, Math.min(left, box.width - drag.origin.w * size.x + GAP));
      const yPx = Math.max(0, top);
      root.style.setProperty("--carry", `translate3d(${xPx}px, ${yPx}px, 0)`);
      positions.current.set(drag.id, { x: xPx, y: yPx });
      const x = Math.round(left / size.x);
      const y = Math.max(0, Math.round(top / size.y));
      key = `${x},${y}`;
      next = () => place(drag.base, drag.id, { x, y }, size.x);
    } else {
      const right = px - box.left + drag.grabX;
      const bottom = py - box.top + drag.grabY;
      const w = Math.min(COLUMNS - drag.origin.x, Math.round((right - drag.origin.x * size.x + GAP) / size.x));
      const h = Math.round((bottom - drag.origin.y * size.y + GAP) / size.y);
      key = `${w}x${h}`;
      next = () => arrange(drag.base, drag.id, { w, h });
    }
    // The layout only changes when the target cell does.
    if (key !== lastCell.current) {
      lastCell.current = key;
      landing.current = next();
      setPreview(landing.current);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [drag]);

  useLayoutEffect(() => {
    if (!drag) return;
    const scroller = canvas.current?.closest(".sp-body") as HTMLElement | null;
    let frame = 0;
    // Near the top or bottom of the scrolling area, scroll, faster the
    // closer the pointer is to the edge.
    const tick = () => {
      frame = requestAnimationFrame(tick);
      if (!scroller) return;
      const box = scroller.getBoundingClientRect();
      const y = pointer.current.y;
      const speed = y < box.top + EDGE ? -(box.top + EDGE - y) / EDGE : y > box.bottom - EDGE ? (y - (box.bottom - EDGE)) / EDGE : 0;
      if (speed) scroller.scrollTop += Math.max(-1, Math.min(1, speed)) * MAX_SCROLL;
    };
    frame = requestAnimationFrame(tick);
    const onMove = (event: PointerEvent) => {
      if (event.pointerId !== drag.pointerId) return;
      pointer.current = { x: event.clientX, y: event.clientY };
      update();
    };
    let finished = false;
    const finish = (commit: boolean) => {
      if (finished) return;
      finished = true;
      const result = commit ? landing.current : null;
      landing.current = null;
      setDrag(null);
      setPreview(null);
      if (!result) return;
      const changed = result.some((w) => {
        const before = drag.base.find((b) => b.id === w.id);
        return !before || before.x !== w.x || before.y !== w.y || before.w !== w.w || before.h !== w.h;
      });
      // What the preview showed is what's kept: no settling afterwards.
      if (changed) onChange(result);
    };
    const onEnd = (event: PointerEvent) => {
      if (event.pointerId !== drag.pointerId) return;
      if (event.type === "pointerup") onMove(event);
      finish(event.type === "pointerup");
    };
    const cancelDrag = () => finish(false);
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") cancelDrag();
      event.stopPropagation();
    };
    window.addEventListener("blur", cancelDrag);
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("lostpointercapture", onEnd);
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onEnd);
    window.addEventListener("pointercancel", onEnd);
    scroller?.addEventListener("scroll", update);
    update();
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("blur", cancelDrag);
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("lostpointercapture", onEnd);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onEnd);
      window.removeEventListener("pointercancel", onEnd);
      scroller?.removeEventListener("scroll", update);
    };
  }, [drag, update, onChange]);

  // Widgets that change place glide there instead of jumping, as icons do
  // on a phone's home screen. Positions are kept relative to the canvas,
  // so scrolling doesn't count as moving.
  useLayoutEffect(() => {
    const root = canvas.current;
    if (!root) return;
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const next = new Map<string, { x: number; y: number }>();
    root.querySelectorAll<HTMLElement>(".wd").forEach((el) => {
      const id = el.dataset.id!;
      const before = positions.current.get(id);
      const carried = drag?.id === id && drag.mode === "move";
      const at = carried && before ? before : { x: el.offsetLeft, y: el.offsetTop };
      next.set(id, at);
      const motion = el.getAnimations().find(a => a.id === "space-move");
      if (still || !before || el.classList.contains("dragged")) {
        motion?.cancel();
        return;
      }
      if (before.x === at.x && before.y === at.y) return;
      const offset = motion ? new DOMMatrixReadOnly(getComputedStyle(el).transform) : null;
      motion?.cancel();
      const dx = before.x - at.x + (offset?.m41 ?? 0);
      const dy = before.y - at.y + (offset?.m42 ?? 0);
      if (Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
      el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], { id: "space-move", duration: 155, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)" });
    });
    positions.current = next;
  }, [shown, drag]);

  const height = Math.max(rows([...at.values()]), drag ? rows(drag.base) : 0) + (drag ? 1 : 0);
  const quietChange = (widgetId: string, patch: Partial<Widget>) => onQuiet?.(widgets.map((w) => (w.id === widgetId ? { ...w, ...patch } : w)));

  return (
    <div
      ref={canvas}
      className={"sp-canvas" + (editing ? " editing" : "") + (drag ? " dragging" : "")}
      style={{
        gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
        gridTemplateRows: `repeat(${Math.max(height, 1)}, ${ROW_HEIGHT}px)`,
        gap: GAP,
        minWidth: editing ? NARROW : undefined,
        backgroundSize: `calc((100% + ${GAP}px) / ${columns}) ${ROW_HEIGHT + GAP}px`,
        backgroundPosition: `${-GAP / 2}px ${-GAP / 2}px`,
      }}
      onPointerMove={(event) => {
        const start = pending.current;
        if (!start || event.pointerId !== start.pointerId || !(event.buttons & 1)) return;
        if (Math.hypot(event.clientX - start.startX, event.clientY - start.startY) < 5) return;
        pending.current = null;
        pointer.current = { x: event.clientX, y: event.clientY };
        setDrag(start);
      }}
      onLostPointerCapture={() => { pending.current = null; }}
      onPointerDown={(event) => event.target === event.currentTarget && onSelect(null)}
    >
      {drag?.mode === "move" &&
        (() => {
          // Where it will land: the slot under the widget being carried.
          const target = clampRect(shown.find((w) => w.id === drag.id)!);
          return <div className="sp-drop" aria-hidden="true" style={{ gridColumn: `${target.x + 1} / span ${target.w}`, gridRow: `${target.y + 1} / span ${target.h}` }} />;
        })()}
      {inReadingOrder.map((widget) => {
        const isDragged = drag?.id === widget.id;
        const floating = isDragged && drag.mode === "move";
        const settled = at.get(widget.id)!;
        const configurable = widget.kind !== "unknown";
        const title = widgetTitle(widget);
        return (
          <div
            key={widget.id}
            className={"wd" + (editing ? " editable" : "") + (selected === widget.id ? " selected" : "") + (isDragged ? " dragged" : "")}
            // --tools: how many tool buttons, so the title ends before them.
            style={
              floating
                ? {
                    position: "absolute",
                    left: 0,
                    top: 0,
                    transform: "var(--carry)",
                    width: settled.w * cell().x - GAP,
                    height: settled.h * cell().y - GAP,
                    ["--tools" as string]: configurable ? 3 : 2,
                  }
                : { gridColumn: `${settled.x + 1} / span ${settled.w}`, gridRow: `${settled.y + 1} / span ${settled.h}`, ["--tools" as string]: configurable ? 3 : 2 }
            }
            data-kind={widget.kind}
            data-id={widget.id}
            onPointerDown={(event) => {
              if (!editing) return;
              const target = event.target as HTMLElement;
              if (target.closest("button, textarea, input, .wd-resize")) return;
              begin(event, widget, "move");
            }}
            role="group"
            tabIndex={editing ? 0 : undefined}
            onFocus={(event) => editing && event.target === event.currentTarget && onSelect(widget.id)}
            aria-label={editing ? `${title}, ${KIND_NAMES[widget.kind].toLowerCase()}, column ${settled.x + 1}, row ${settled.y + 1}, ${settled.w} by ${settled.h}` : title}
          >
            <WidgetBody
              widget={widget}
              still={editing}
              onWindow={!editing && !onQuiet ? undefined : (seconds) => (editing ? onChange(widgets.map((w) => (w.id === widget.id ? { ...w, window: seconds } : w))) : quietChange(widget.id, { window: seconds }))}
              onText={!onQuiet ? undefined : (text) => quietChange(widget.id, { text: text.slice(0, 20000) })}
            />
            {editing && (
              <>
                <div className="wd-tools">
                  {configurable && (
                    <button onClick={() => onConfigure(widget)} title="Settings (Enter)" aria-label={`Settings for ${title}`}>
                      <SlidersHorizontal size={13} />
                    </button>
                  )}
                  <button onClick={() => onDuplicate(widget)} title="Duplicate" aria-label={`Duplicate ${title}`}>
                    <Copy size={13} />
                  </button>
                  <button onClick={() => onRemove(widget.id)} title="Remove (Delete)" aria-label={`Remove ${title}`}>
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
