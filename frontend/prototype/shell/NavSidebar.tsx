// The sidebar: the vehicle's identity, then search,
// Connection, Spaces and the app's pages in sections. No footer. Collapses to
// a 52 px rail (Ctrl B).

import {
  Activity,
  Bell,
  Bot,
  Car,
  CarFront,
  ChevronDown,
  ClipboardCheck,
  Cpu,
  Disc,
  FlaskConical,
  Factory,
  Gauge,
  House,
  LayoutGrid,
  PanelLeftClose,
  PanelLeftOpen,
  Plug,
  Plus,
  Rows3,
  Search,
  SlidersHorizontal,
  SquareTerminal,
  TriangleAlert,
  type LucideIcon,
} from "lucide-react";
import { useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent } from "react";
import { scrollFade } from "../../src/lib/scrollFade";
import { useStore } from "../../src/lib/store";
import { agent } from "../../src/state/agent";
import { connection, portLabel, vehicle } from "../../src/state/connection";
import { dtcs } from "../../src/state/dtcs";
import { settings } from "../../src/state/settings";
import { ui, type ScreenId } from "../../src/state/ui";
import { renameSpace } from "../space/document";
import { alerts } from "../space/alerts";
import { player } from "../space/recordings";
import { cars, carName, carTitle, vinText } from "./cars";
import { library, recentSpaces, spaceById, togglePin, type SpaceEntry } from "./library";
import { pinnedInOrder, recentInOrder, useRowDrag } from "./reorder";
import { recordedOn, recordingTitle } from "./RecordingsPage";
import { RenameField, SpaceMenu } from "./SpaceMenu";
import {
  MAX_WIDTH,
  MIN_WIDTH,
  nav,
  openPage,
  openSpace,
  createAndOpen,
  PAGES,
  toggleCollapsed,
  toggleSection,
  type SectionId,
} from "./nav";

const ICONS: Partial<Record<ScreenId, LucideIcon>> = {
  home: House,
  "connect-settings": Plug,
  library: LayoutGrid,
  dashboard: Gauge,
  graphs: Activity,
  recordings: Disc,
  alerts: Bell,
  "view-dtcs": TriangleAlert,
  "readiness-tests": ClipboardCheck,
  "monitor-tests": FlaskConical,
  "maker-readings": Factory,
  computers: Cpu,
  vin: Car,
  cars: CarFront,
  edit: Rows3,
  terminal: SquareTerminal,
  agent: Bot,
  settings: SlidersHorizontal,
};

const SECTIONS: { id: Exclude<SectionId, "spaces">; title: string }[] = [
  { id: "diagnostics", title: "Diagnostics" },
  { id: "data", title: "Data" },
  { id: "vehicle", title: "Vehicle" },
  { id: "tools", title: "Tools" },
];

const PINNED_SHOWN = 5;
const RECENT_SHOWN = 5;

export const isMac = navigator.platform.toLowerCase().includes("mac");
export const MOD = isMac ? "⌘" : "Ctrl";

// ------------------------------------------------------- vehicle identity

type LinkKind = "none" | "adapter" | "vehicle" | "demo";

function useLink(): { kind: LinkKind; text: string; detail: string } {
  const connected = useStore(connection, (s) => s.connected);
  const demo = useStore(connection, (s) => s.demo);
  const quiet = useStore(connection, (s) => s.vehicleQuiet);
  const port = portLabel(useStore(connection, (s) => s.serialPort));
  const playing = useStore(player, (s) => s.open !== null);
  if (playing) return { kind: "demo", text: "Playing a recording", detail: "Playing a recording, not connected" };
  if (!connected) return { kind: "none", text: "Not connected", detail: "No adapter connected" };
  if (demo) return { kind: "demo", text: "Demo mode", detail: "Demo mode: recorded example data, not a vehicle" };
  if (quiet) return { kind: "adapter", text: "Adapter only", detail: `Adapter connected on ${port}, vehicle not answering` };
  return { kind: "vehicle", text: `Connected · ${port}`, detail: `Adapter and vehicle connected on ${port}` };
}

function VehicleIdentity({ collapsed }: { collapsed: boolean }) {
  const link = useLink();
  const details = useStore(vehicle, (s) => s.details);
  const partial = useStore(settings, (s) => s.values.showPartialVin);
  const last = useStore(cars, (s) => s.list[0]);
  const known = useStore(cars, (s) => s.list.find((car) => car.id === s.current));
  // Between connections it stays the car it was.
  const own = known ?? (link.kind === "none" ? last : undefined);
  const playing = useStore(player, (s) => s.open);
  const name = playing ? recordingTitle(playing) : own ? carTitle(own) : link.kind === "none" ? "No car yet" : carName(details);
  const vin = playing ? recordedOn(playing) : vinText(details?.vin ?? own?.vin, partial);
  const onConnect = useStore(ui, (s) => s.screen === "connect-settings");

  if (collapsed) {
    return (
      <div className="nv-veh-rail">
        <button
          className={"nv-icon" + (onConnect ? " on" : "")}
          title={`${link.detail}\n${name}\n${vin}`}
          aria-label={`Connection: ${link.detail}. ${name}. ${vin}`}
          onClick={() => openPage("connect-settings")}
        >
          <i className={`nv-globe ${link.kind}`} aria-hidden="true" />
        </button>
      </div>
    );
  }

  return (
    <div className="nv-veh">
      <div className="nv-veh-top">
        <span className="nv-veh-status" title={link.detail}>
          <i className={`nv-globe ${link.kind}`} aria-hidden="true" />
          <span>{link.text}</span>
        </span>
        <button className="nv-icon nv-collapse" onClick={toggleCollapsed} title={`Collapse sidebar (${MOD} B)`} aria-label="Collapse sidebar">
          <PanelLeftClose size={16} />
        </button>
      </div>
      <b className="nv-veh-name">{name}</b>
      <span className="nv-veh-vin">{vin}</span>
    </div>
  );
}

// ------------------------------------------------------------------- rows

/** In the rail there is no room for counts, only a dot. */
function Badge({ screen, rail = false }: { screen: ScreenId; rail?: boolean }) {
  const codes = useStore(dtcs, (s) => s.codes.length);
  const agentRunning = useStore(agent, (s) => s.running);
  const spaces = useStore(library, (s) => s.spaces.length);
  const over = useStore(alerts, (s) => s.over.size);
  if (screen === "alerts" && over > 0) return rail ? <i className="nv-running warn" /> : <span className="nv-count">{over}</span>;
  if (screen === "view-dtcs" && codes > 0) return rail ? <i className="nv-running warn" /> : <span className="nv-count">{codes}</span>;
  if (screen === "library") return rail ? null : <span className="nv-count">{spaces}</span>;
  if (screen === "agent" && agentRunning) return <i className="nv-running" title="Server running" />;
  return null;
}

const shortcuts: ScreenId[] = ["library", "dashboard", "graphs", "view-dtcs", "readiness-tests"];
function shortcutTitle(screen: ScreenId, title: string) {
  const slot = shortcuts.indexOf(screen);
  return slot < 0 ? title : `${title} (Alt+${slot + 1})`;
}

function PageRow({ screen, title }: { screen: ScreenId; title: string }) {
  // The trash is part of Spaces.
  const active = useStore(ui, (s) => s.screen === screen || (screen === "library" && s.screen === "trash"));
  const Icon = ICONS[screen] ?? LayoutGrid;
  return (
    <button title={shortcutTitle(screen, title)} className={"nv-row" + (active ? " on" : "")} aria-current={active ? "page" : undefined} onClick={() => openPage(screen)}>
      <Icon size={16} />
      <span className="nv-label">{title}</span>
      <Badge screen={screen} />
    </button>
  );
}

function SpaceRow({ space }: { space: SpaceEntry }) {
  const onSpace = useStore(ui, (s) => s.screen === "space");
  const isOpen = useStore(nav, (s) => s.openSpace === space.id);
  const [renaming, setRenaming] = useState(false);
  const active = onSpace && isOpen;
  return (
    <div className={"nv-row nv-sub nv-space" + (active ? " on" : "")} data-row={space.id}>
      {renaming ? (
        <RenameField
          name={space.name}
          onDone={(name) => {
            setRenaming(false);
            if (name !== null) renameSpace(space.id, name);
          }}
        />
      ) : (
        <button className="nv-space-open" aria-current={active ? "page" : undefined} onClick={() => openSpace(space.id)}>
          <span className="nv-label">{space.name}</span>
        </button>
      )}
      {!renaming && <SpaceMenu space={space} onRename={() => setRenaming(true)} />}
    </div>
  );
}

function SpacesTree() {
  const spaces = useStore(library, (s) => s.spaces);
  const showAll = useStore(nav, (s) => s.showAllPinned);
  const openId = useStore(nav, (s) => s.openSpace);
  const order = useStore(nav, (s) => s.order);

  const pinned = pinnedInOrder(spaces, order);
  const shownPinned = showAll ? pinned.slice() : pinned.slice(0, PINNED_SHOWN);
  // Keep existing slots stable while the user visits Spaces. Refresh the
  // ordering when the tree reopens, and fill vacancies after pin/delete.
  const [slots, setSlots] = useState(() => recentInOrder(recentSpaces(spaces, RECENT_SHOWN), order).map(s => s.id));
  const recent = spaces.filter(s => !s.pinned && slots.includes(s.id))
    .sort((a, b) => slots.indexOf(a.id) - slots.indexOf(b.id));
  if (recent.length < RECENT_SHOWN) {
    recent.push(...recentSpaces(spaces.filter(s => !slots.includes(s.id)), RECENT_SHOWN - recent.length));
  }
  // The open Space is always listed. One that wasn't takes the last row of
  // its group, so the list keeps its height and nothing under it moves.
  const open = spaces.find((space) => space.id === openId);
  if (open && !shownPinned.includes(open) && !recent.includes(open)) {
    const group = open.pinned ? shownPinned : recent;
    group[Math.max(0, group.length - 1)] = open;
  }

  useEffect(() => {
    if (recent.length !== slots.length || recent.some((s, i) => slots[i] !== s.id)) setSlots(recent.map(s => s.id));
  }, [recent, slots]);

  /** Takes the list as it was left, top to bottom, with "#recent" where the
   *  Recent label is. A Space dropped in the other group is pinned or
   *  unpinned. */
  const drop = (rows: string[], id: string) => {
    const label = rows.indexOf("#recent");
    const ids = (part: string[]) => part.filter((row) => !row.startsWith("#"));
    const top = ids(label < 0 ? rows : rows.slice(0, label));
    const hidden = pinned.filter((space) => !shownPinned.includes(space) && space.id !== id).map((space) => space.id);
    const bottom = label < 0 ? [] : ids(rows.slice(label + 1));
    // One too many after unpinning: the last one goes, but not the Space
    // just dropped or the open one.
    while (bottom.length > RECENT_SHOWN) {
      const extra = bottom.findLastIndex((row) => row !== id && row !== openId);
      bottom.splice(extra, 1);
    }
    const placed = [...top, ...hidden, ...bottom];
    const known = new Set(spaces.map((space) => space.id));
    nav.set({
      order: [...placed, ...order.filter((row) => !placed.includes(row) && known.has(row))],
      // Dropped past the fold: show it rather than have it vanish.
      showAllPinned: showAll || top.indexOf(id) >= PINNED_SHOWN,
    });
    setSlots(bottom);
    if (spaceById(id) && spaceById(id)!.pinned !== top.includes(id)) togglePin(id);
  };
  const { tree, onPointerDown, onKeyDown } = useRowDrag(drop);

  return (
    <div className="nv-tree" ref={tree} onPointerDown={onPointerDown} onKeyDown={onKeyDown}>
      <button className="nv-row nv-sub nv-new" onClick={() => void createAndOpen()}>
        <Plus size={15} />
        <span className="nv-label">New Space</span>
      </button>
      {pinned.length > 0 && <div className="nv-tree-label">Pinned</div>}
      {shownPinned.map((space) => (
        <SpaceRow key={space.id} space={space} />
      ))}
      {pinned.length > PINNED_SHOWN && (
        <button className="nv-row nv-sub nv-more" data-row="#more" onClick={() => nav.set({ showAllPinned: !showAll })}>
          <span className="nv-label">{showAll ? "Show fewer" : `Show ${pinned.length - PINNED_SHOWN} more`}</span>
        </button>
      )}
      {recent.length > 0 && <div className="nv-tree-label" data-row="#recent">Recent</div>}
      {recent.map((space) => (
        <SpaceRow key={space.id} space={space} />
      ))}
    </div>
  );
}

function SectionHeader({ id, title }: { id: SectionId; title: string }) {
  const closed = useStore(nav, (s) => s.closed.includes(id));
  return (
    <button className={"nv-sec" + (closed ? " closed" : "")} aria-expanded={!closed} onClick={() => toggleSection(id)}>
      {title}
      <ChevronDown size={14} />
    </button>
  );
}

// --------------------------------------------------------------- sidebar

/** Up and Down move between rows, as in a list. */
function moveFocus(event: ReactKeyboardEvent<HTMLElement>) {
  if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
  const rows = Array.from(event.currentTarget.querySelectorAll<HTMLElement>("button"));
  const at = rows.indexOf(document.activeElement as HTMLElement);
  if (at === -1) return;
  event.preventDefault();
  rows[Math.min(rows.length - 1, Math.max(0, at + (event.key === "ArrowDown" ? 1 : -1)))]?.focus();
}

function ResizeHandle() {
  const start = useRef<{ x: number; width: number } | null>(null);

  const onDown = (event: PointerEvent<HTMLDivElement>) => {
    start.current = { x: event.clientX, width: nav.get().width };
    event.currentTarget.setPointerCapture(event.pointerId);
  };
  const onMove = (event: PointerEvent<HTMLDivElement>) => {
    if (!start.current) return;
    const width = Math.round(start.current.width + event.clientX - start.current.x);
    nav.set({ width: Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, width)) });
  };
  const onUp = () => (start.current = null);

  return (
    <div
      className="nv-resize"
      role="separator"
      aria-orientation="vertical"
      title="Drag to resize"
      onPointerDown={onDown}
      onPointerMove={onMove}
      onPointerUp={onUp}
      onDoubleClick={() => nav.set({ width: 236 })}
    />
  );
}

function Rail() {
  const screen = useStore(ui, (s) => s.screen);
  const hideAi = useStore(settings, (s) => s.values.hideAi);
  // The same pages in the same order as the open sidebar.
  const items: ScreenId[] = ["home", "library", ...SECTIONS.flatMap(({ id }) => PAGES.filter((page) => page.section === id).map((page) => page.screen))];
  return (
    <>
      <VehicleIdentity collapsed />
      <button className="nv-icon" title={`Expand sidebar (${MOD} B)`} onClick={toggleCollapsed}>
        <PanelLeftOpen size={17} />
      </button>
      <button className="nv-icon" title={`Search (${MOD} K)`} onClick={() => nav.set({ paletteOpen: true })}>
        <Search size={17} />
      </button>
      <div className="nv-rail-line" />
      {items.filter((id) => id !== "agent" || !hideAi).map((id) => {
        const Icon = ICONS[id]!;
        const page = PAGES.find((p) => p.screen === id)!;
        const active = screen === id || (id === "library" && (screen === "space" || screen === "trash"));
        return (
          <button key={id} className={"nv-icon" + (active ? " on" : "")} title={shortcutTitle(id, page.title)} aria-label={page.title} onClick={() => openPage(id)}>
            <Icon size={17} />
            <Badge screen={id} rail />
          </button>
        );
      })}
    </>
  );
}

export function NavSidebar() {
  const collapsed = useStore(nav, (s) => s.collapsed);
  const width = useStore(nav, (s) => s.width);
  const closed = useStore(nav, (s) => s.closed);
  const hideAi = useStore(settings, (s) => s.values.hideAi);

  // The sidebar is the first column of the page grid (body, styles.css).
  useEffect(() => {
    document.body.style.gridTemplateColumns = `${collapsed ? 52 : width}px minmax(0, 1fr)`;
  }, [collapsed, width]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (document.querySelector("dialog[open], .pk-backdrop") || nav.get().paletteOpen ||
          (event.target as HTMLElement).closest("input, textarea, select, [contenteditable]")) return;
      if (event.altKey && !event.ctrlKey && !event.metaKey && /^[1-5]$/.test(event.key)) {
        event.preventDefault();
        openPage(shortcuts[Number(event.key) - 1]);
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "b") {
        event.preventDefault();
        toggleCollapsed();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  if (collapsed) {
    return (
      <nav className="nv-side rail" aria-label="Main" onKeyDown={moveFocus}>
        <Rail />
      </nav>
    );
  }

  return (
    <nav className="nv-side" aria-label="Main">
      <VehicleIdentity collapsed={false} />
      <button className="nv-search" onClick={() => nav.set({ paletteOpen: true })}>
        <Search size={15} />
        Search
        <kbd>{MOD} K</kbd>
      </button>
      <div className="nv-scroll fades" ref={scrollFade} onKeyDown={moveFocus}>
        <PageRow screen="home" title="Home" />
        <PageRow screen="connect-settings" title="Connection" />
        <div className="nv-library"><PageRow screen="library" title="Spaces" />
        <button className="nv-fold" title={closed.includes("spaces") ? "Expand Spaces" : "Collapse Spaces"}
          aria-expanded={!closed.includes("spaces")} onClick={() => toggleSection("spaces")}><ChevronDown size={14}/></button></div>
        {!closed.includes("spaces") && <SpacesTree />}
        {SECTIONS.map((section) => (
          <div key={section.id}>
            <SectionHeader id={section.id} title={section.title} />
            {!closed.includes(section.id) &&
              PAGES.filter((page) => page.section === section.id && (page.screen !== "agent" || !hideAi)).map((page) => (
                <PageRow key={page.screen} screen={page.screen} title={page.title} />
              ))}
          </div>
        ))}
      </div>
      <ResizeHandle />
    </nav>
  );
}
