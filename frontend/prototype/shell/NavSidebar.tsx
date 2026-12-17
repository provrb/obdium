// The proposed sidebar: vehicle identity at the top, then search, Spaces and
// the app's pages in sections. No footer. Collapses to a 52 px rail (Ctrl B).

import {
  Activity,
  Bot,
  Car,
  ChevronDown,
  ClipboardCheck,
  Gauge,
  LayoutGrid,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Rows3,
  Search,
  SlidersHorizontal,
  SquareTerminal,
  TriangleAlert,
  type LucideIcon,
} from "lucide-react";
import { useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent } from "react";
import { useStore } from "../../src/lib/store";
import { agent } from "../../src/state/agent";
import { connection, vehicle, type VehicleDetails } from "../../src/state/connection";
import { dtcs } from "../../src/state/dtcs";
import { settings } from "../../src/state/settings";
import { ui, type ScreenId } from "../../src/state/ui";
import { BUILD, BUILD_ID, BUILD_REPORT } from "./build";
import { createSpace, library, recentSpaces, renameSpace, type SpaceEntry } from "./library";
import { RenameField, SpaceMenu } from "./SpaceMenu";
import {
  MAX_WIDTH,
  MIN_WIDTH,
  nav,
  openPage,
  openSpace,
  PAGES,
  toggleCollapsed,
  toggleSection,
  type SectionId,
} from "./nav";

const ICONS: Partial<Record<ScreenId, LucideIcon>> = {
  library: LayoutGrid,
  dashboard: Gauge,
  graphs: Activity,
  "view-dtcs": TriangleAlert,
  "readiness-tests": ClipboardCheck,
  vin: Car,
  edit: Rows3,
  terminal: SquareTerminal,
  agent: Bot,
  settings: SlidersHorizontal,
};

const SECTIONS: { id: Exclude<SectionId, "spaces">; title: string }[] = [
  { id: "diagnostics", title: "Diagnostics" },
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
  const port = useStore(connection, (s) => s.serialPort);
  if (!connected) return { kind: "none", text: "Not connected", detail: "No adapter connected" };
  if (demo) return { kind: "demo", text: "Demo mode", detail: "Demo mode: recorded example data, not a vehicle" };
  if (quiet) return { kind: "adapter", text: "Adapter only", detail: `Adapter connected on ${port}, vehicle not answering` };
  return { kind: "vehicle", text: `Connected · ${port}`, detail: `Adapter and vehicle connected on ${port}` };
}

const titleCase = (text: string) => text.toLowerCase().replace(/\b\p{L}/gu, (c) => c.toUpperCase());

export function carName(details: VehicleDetails | null) {
  if (!details || !details.make) return "Unknown vehicle";
  return [details.year, titleCase(details.make), details.model].filter(Boolean).join(" ");
}

/** Follows the "Show partial VIN" preference: the serial part is hidden. */
export function vinText(vin: string | undefined, partial: boolean) {
  if (!vin) return "VIN not read";
  const upper = vin.toUpperCase();
  return "VIN " + (partial ? upper.slice(0, 6) + "•".repeat(Math.max(0, upper.length - 6)) : upper);
}

function VehicleIdentity({ collapsed }: { collapsed: boolean }) {
  const link = useLink();
  const details = useStore(vehicle, (s) => s.details);
  const partial = useStore(settings, (s) => s.values.showPartialVin);
  const name = carName(details);
  const vin = vinText(details?.vin, partial);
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
    <div className={"nv-veh" + (onConnect ? " on" : "")}>
      <button className="nv-veh-main" onClick={() => openPage("connect-settings")} title={`${link.detail}. Open connection.`}>
        <span className="nv-veh-status">
          <i className={`nv-globe ${link.kind}`} aria-hidden="true" />
          {link.text}
        </span>
        <b className="nv-veh-name">{name}</b>
        <span className="nv-veh-vin">{vin}</span>
      </button>
      <button className="nv-icon nv-collapse" onClick={toggleCollapsed} title={`Collapse sidebar (${MOD} B)`}>
        <PanelLeftClose size={16} />
      </button>
    </div>
  );
}

// ------------------------------------------------------------------- rows

/** In the rail there is no room for counts, only a dot. */
function Badge({ screen, rail = false }: { screen: ScreenId; rail?: boolean }) {
  const codes = useStore(dtcs, (s) => s.codes.length);
  const agentRunning = useStore(agent, (s) => s.running);
  const spaces = useStore(library, (s) => s.spaces.length);
  if (screen === "view-dtcs" && codes > 0) return rail ? <i className="nv-running warn" /> : <span className="nv-count">{codes}</span>;
  if (screen === "library") return rail ? null : <span className="nv-count">{spaces}</span>;
  if (screen === "agent" && agentRunning) return <i className="nv-running" title="Server running" />;
  return null;
}

function PageRow({ screen, title }: { screen: ScreenId; title: string }) {
  const active = useStore(ui, (s) => s.screen === screen);
  const Icon = ICONS[screen] ?? LayoutGrid;
  return (
    <button className={"nv-row" + (active ? " on" : "")} aria-current={active ? "page" : undefined} onClick={() => openPage(screen)}>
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
    <div className={"nv-row nv-sub nv-space" + (active ? " on" : "")}>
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

  const pinned = spaces.filter((space) => space.pinned);
  const shownPinned = showAll ? pinned : pinned.slice(0, PINNED_SHOWN);
  const recent = recentSpaces(spaces, RECENT_SHOWN);

  // The open Space is always visible, even when it is neither shown pinned
  // nor among the recent ones.
  const open = spaces.find((space) => space.id === openId);
  const openHidden = open && !shownPinned.includes(open) && !recent.includes(open);

  return (
    <div className="nv-tree">
      <button className="nv-row nv-sub nv-new" onClick={() => openSpace(createSpace().id)}>
        <Plus size={15} />
        <span className="nv-label">New Space</span>
      </button>
      {pinned.length > 0 && <div className="nv-tree-label">Pinned</div>}
      {shownPinned.map((space) => (
        <SpaceRow key={space.id} space={space} />
      ))}
      {pinned.length > PINNED_SHOWN && (
        <button className="nv-row nv-sub nv-more" onClick={() => nav.set({ showAllPinned: !showAll })}>
          <span className="nv-label">{showAll ? "Show fewer" : `Show ${pinned.length - PINNED_SHOWN} more`}</span>
        </button>
      )}
      {openHidden && <SpaceRow space={open} />}
      {recent.length > 0 && <div className="nv-tree-label">Recent</div>}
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

// ------------------------------------------------------------- build tag

const buildTitle = `${BUILD_ID}\nInterface generation ${BUILD.generation}, codename ${BUILD.codename}.\nOBDium ${BUILD.version}, ${BUILD.kind}. A preview, not a release.\nClick to copy for a bug report.`;

/** The interface's build name, quietly at the end of the list. */
function BuildTag() {
  const [note, setNote] = useState<string | null>(null);
  const copy = () => {
    const show = (text: string) => {
      setNote(text);
      setTimeout(() => setNote(null), 1400);
    };
    if (!navigator.clipboard) return show("couldn't copy");
    navigator.clipboard.writeText(BUILD_REPORT).then(
      () => show("copied"),
      () => show("couldn't copy"),
    );
  };

  return (
    <button className="nv-build" title={buildTitle} aria-label={`Build ${BUILD_ID}. Copy.`} onClick={copy}>
      <span className="nv-build-id">{BUILD_ID}</span>
      <span className="nv-build-detail">{note ?? `${BUILD.version} · ${BUILD.kind}`}</span>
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
  const items: ScreenId[] = ["library", "dashboard", "graphs", "view-dtcs", "readiness-tests", "vin", "edit", "terminal", "agent", "settings"];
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
      {items.map((id) => {
        const Icon = ICONS[id]!;
        const page = PAGES.find((p) => p.screen === id)!;
        const active = screen === id || (id === "library" && screen === "space");
        return (
          <button key={id} className={"nv-icon" + (active ? " on" : "")} title={page.title} aria-label={page.title} onClick={() => openPage(id)}>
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

  // The sidebar is the first column of the page grid (body, styles.css).
  useEffect(() => {
    document.body.style.gridTemplateColumns = `${collapsed ? 52 : width}px minmax(0, 1fr)`;
  }, [collapsed, width]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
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
      <div className="nv-scroll" onKeyDown={moveFocus}>
        <PageRow screen="library" title="Spaces" />
        <SpacesTree />
        {SECTIONS.map((section) => (
          <div key={section.id}>
            <SectionHeader id={section.id} title={section.title} />
            {!closed.includes(section.id) &&
              PAGES.filter((page) => page.section === section.id).map((page) => (
                <PageRow key={page.screen} screen={page.screen} title={page.title} />
              ))}
          </div>
        ))}
        <BuildTag />
      </div>
      <ResizeHandle />
    </nav>
  );
}
