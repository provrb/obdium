import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Plus, Search, X } from "lucide-react";
import { scrollFade } from "../../src/lib/scrollFade";
import { useStore } from "../../src/lib/store";
import { useModal } from "../shell/useModal";
import { createSpace, library, widgetCount } from "../shell/library";
import { nav, openSpace } from "../shell/nav";
import { docs, loadDocument, MAX_WIDGETS, newWidgetId, saveWidgets, type Widget } from "./document";
import { firstFree, SIZES } from "./grid";
import { sourceForLegacy, type SourceInfo } from "./sources";

const SHOW_AS = [
  { kind: "value", name: "Value", description: "One number, with low and high." },
  { kind: "graph", name: "Graph", description: "The reading over time." },
  { kind: "gauge", name: "Gauge", description: "One reading on a dial." },
  { kind: "bar", name: "Bar", description: "One reading on a scale." },
] as const;

export function AddReading({ name }: { name: string }) {
  const source = sourceForLegacy(name);
  const [open, setOpen] = useState(false);
  if (!source) return null;
  return <>
    <button type="button" className="alt-add" title="Add to Space" aria-label={`Add ${source.name} to Space`}
      onClick={event => { event.stopPropagation(); setOpen(true); }}><Plus size={15}/></button>
    {open && <Destination source={source} close={() => setOpen(false)}/>}
  </>;
}

function Destination({ source, close }: { source: SourceInfo; close: () => void }) {
  const spaces = useStore(library, s => s.spaces);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const [kind, setKind] = useState<(typeof SHOW_AS)[number]["kind"]>("value");
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => field.current?.focus(), []);
  const box = useRef<HTMLDivElement>(null);
  useModal(box, () => !busy && close());
  const matches = spaces.filter(s => !s.readOnly && s.layout.length < MAX_WIDGETS && s.name.toLowerCase().includes(query.toLowerCase()));
  async function add(existing?: string) {
    if (busy) return;
    setBusy(true);
    setProblem("");
    try {
      const size = SIZES[kind].default;
      const widget: Widget = { id: newWidgetId(), kind, ...size, x: 0, y: 0, bindings: [source.id] };
      const id = existing ?? await createSpace("blank", [widget]);
      if (!id) return;
      if (existing) {
        await loadDocument(id);
        const current = docs.get().bySpace.get(id);
        if (current?.status !== "ready" || current.readOnly || current.widgets.length >= MAX_WIDGETS) {
          setProblem("That Space is full or read only.");
          return;
        }
        Object.assign(widget, firstFree(current.widgets, size));
        if (await saveWidgets(id, [...current.widgets, widget]) !== "saved") return;
      } else nav.set({ fresh: id });
      close();
      openSpace(id);
    } finally { setBusy(false); }
  }
  // The same frame as Add widget: how to show it on the left, what to pick
  // on the right. Picking a Space adds the reading and opens it.
  return createPortal(
    <div className="pk-backdrop" onPointerDown={(event) => event.target === event.currentTarget && !busy && close()}>
      <div className="pk pk-compact" ref={box} role="dialog" aria-modal="true" aria-label={`Add ${source.name} to a Space`}>
        <div className="pk-head">
          <b>Add {source.name.charAt(0).toLowerCase() + source.name.slice(1)} to a Space</b>
          <button className="pk-close" onClick={close} disabled={busy} aria-label="Close">
            <X size={15} />
          </button>
        </div>
        <div className="pk-main">
          <div className="pk-kinds" role="radiogroup" aria-label="Show as">
            {SHOW_AS.filter((option) => option.kind === "value" || !source.states).map((option) => (
              <button key={option.kind} role="radio" aria-checked={kind === option.kind} className={kind === option.kind ? "on" : ""} onClick={() => setKind(option.kind)}>
                <b>{option.name}</b>
                <span>{option.description}</span>
              </button>
            ))}
          </div>
          <div className="pk-sources">
            <label className="pk-search">
              <Search size={14} />
              <input ref={field} value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search Spaces" aria-label="Search Spaces" />
            </label>
            <div className="pk-list fades" ref={scrollFade}>
              {!query && (
                <button className="pk-source" disabled={busy} onClick={() => void add()}>
                  <Plus size={15} />
                  <span className="pk-name">New Space</span>
                </button>
              )}
              {matches.map((space) => (
                <button key={space.id} className="pk-source" disabled={busy} onClick={() => void add(space.id)}>
                  <span className="pk-name">{space.name}</span>
                  <span className="pk-state">{widgetCount(space.layout)}</span>
                </button>
              ))}
              {query && matches.length === 0 && <div className="pk-none">No matches.</div>}
            </div>
          </div>
        </div>
        {problem && (
          <div className="pk-foot" role="alert">
            <span>{problem}</span>
          </div>
        )}
      </div>
    </div>,
    document.body,
  );
}
