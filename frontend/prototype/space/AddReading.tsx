import { useState } from "react";
import { Plus } from "lucide-react";
import { useStore } from "../../src/lib/store";
import { addNotification } from "../../src/state/notifications";
import { Dialog } from "../shell/Dialog";
import { createSpace, library } from "../shell/library";
import { nav, openSpace } from "../shell/nav";
import { docs, loadDocument, MAX_WIDGETS, newWidgetId, saveWidgets, type Widget } from "./document";
import { firstFree, SIZES } from "./grid";
import { sourceForLegacy, type SourceInfo } from "./sources";

export function AddReading({ name }: { name: string }) {
  const source = sourceForLegacy(name);
  const [open, setOpen] = useState(false);
  if (!source || source.supported === false) return null;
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
  const [kind, setKind] = useState<"value" | "graph" | "gauge">("value");
  const matches = spaces.filter(s => !s.readOnly && s.layout.length < MAX_WIDGETS && s.name.toLowerCase().includes(query.toLowerCase()));
  async function add(existing?: string) {
    if (busy) return;
    setBusy(true);
    try {
      const size = SIZES[kind].default;
      const widget: Widget = { id: newWidgetId(), kind, ...size, x: 0, y: 0, bindings: [source.id] };
      const id = existing ?? await createSpace("blank", [widget]);
      if (!id) return;
      if (existing) {
        await loadDocument(id);
        const current = docs.get().bySpace.get(id);
        if (current?.status !== "ready" || current.readOnly || current.widgets.length >= MAX_WIDGETS) {
          addNotification("Could not add reading", "Choose an editable Space with room for another widget.");
          return;
        }
        Object.assign(widget, firstFree(current.widgets, size));
        if (await saveWidgets(id, [...current.widgets, widget]) !== "saved") return;
      } else nav.set({ fresh: id });
      close();
      openSpace(id);
    } finally { setBusy(false); }
  }
  return <Dialog title={`Add ${source.name} to Space`} close={() => !busy && close()}>
    <div className="alt-choices">{(["value", "graph", "gauge"] as const).map(k =>
      <button className="btn" key={k} aria-pressed={k === kind} onClick={() => setKind(k)}>{k}</button>)}</div>
    <input type="search" placeholder="Find a Space" aria-label="Find a Space" value={query} onChange={e => setQuery(e.target.value)}/>
    <div className="alt-destinations">
      <button disabled={busy} onClick={() => void add()}>+ New Space</button>
      {matches.map(s => <button key={s.id} disabled={busy} onClick={() => void add(s.id)}>{s.name}</button>)}
    </div>
  </Dialog>;
}
