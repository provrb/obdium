// Ctrl K / ⌘K: one box that finds pages, Spaces, templates, readings and a
// few safe actions. Clearing codes and raw adapter commands are never offered.

import { CornerDownLeft, Search } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useStore } from "../../src/lib/store";
import { connection, connectWithChoices, disconnectElm, portLabel } from "../../src/state/connection";
import { codeTitle, hasDescription, lookUpCodes, otherMakersMeaning, scan as scanDtcs } from "../../src/state/dtcs";
import { dashboard } from "../../src/state/readings";
import { settings, updateSettings } from "../../src/state/settings";
import { ui } from "../../src/state/ui";
import { canMark } from "../space/markers";
import { recorder, startRecording, stopRecording } from "../space/recordings";
import { ACCENTS, library, recentSpaces, TEMPLATES } from "./library";
import { createAndOpen, nav, openPage, openSpace, PAGES, toggleCollapsed } from "./nav";
import { MOD } from "./NavSidebar";
import { markNow } from "./SessionBar";

type Kind = "Page" | "Space" | "Template" | "Action" | "Reading" | "Preference" | "Code";

interface Item {
  id: string;
  kind: Kind;
  title: string;
  hint?: string;
  aliases?: string[];
  accent?: string;
  run: () => void;
}

// How much each kind counts for when the text matches equally well.
const KIND_WEIGHT: Record<Kind, number> = {
  Page: 50,
  Action: 40,
  Space: 30,
  Template: 20,
  Preference: 15,
  Reading: 10,
  Code: 0,
};

// ------------------------------------------------------------- frecency

const USE_KEY = "obdium.prototype.palette";

function loadUses(): Record<string, { count: number; last: number }> {
  try {
    return JSON.parse(localStorage.getItem(USE_KEY) ?? "{}");
  } catch {
    return {};
  }
}

function recordUse(id: string) {
  const uses = loadUses();
  uses[id] = { count: (uses[id]?.count ?? 0) + 1, last: Date.now() };
  localStorage.setItem(USE_KEY, JSON.stringify(uses));
}

/** Often and recently chosen items rise; a week halves the boost. */
function frecency(id: string, uses: ReturnType<typeof loadUses>) {
  const use = uses[id];
  if (!use) return 0;
  const weeks = (Date.now() - use.last) / (7 * 24 * 3600 * 1000);
  return Math.min(120, 30 * Math.log2(1 + use.count) * 0.5 ** weeks);
}

// -------------------------------------------------------------- matching

/**
 * Exact, then prefix, then the start of a word, then initials ("ltft"),
 * then anywhere, then letters in order with only small gaps between them.
 */
function matchScore(query: string, text: string): number {
  const t = text.toLowerCase();
  if (t === query) return 1000;
  if (t.startsWith(query)) return 800 - t.length;
  const words = t.split(/[\s&/()·.-]+/).filter(Boolean);
  if (words.some((word) => word.startsWith(query))) return 600 - t.length;
  if (query.length >= 2 && words.map((word) => word[0]).join("").startsWith(query)) return 500 - t.length;
  if (t.includes(query)) return 400 - t.length;

  // Letters scattered across the whole name match almost anything, so a
  // typo-tolerant match must stay compact.
  if (query.length < 3) return 0;
  let at = t.indexOf(query[0]);
  if (at === -1) return 0;
  let gaps = 0;
  for (const c of query.slice(1)) {
    const found = t.indexOf(c, at + 1);
    if (found === -1) return 0;
    gaps += found - at - 1;
    at = found;
  }
  if (gaps > Math.floor(query.length / 3)) return 0;
  return 200 - gaps * 10 - t.length;
}

function score(query: string, item: Item, uses: ReturnType<typeof loadUses>) {
  const best = Math.max(
    matchScore(query, item.title),
    ...(item.aliases ?? []).map((alias) => matchScore(query, alias) * 0.9),
  );
  if (best === 0) return 0;
  return best + KIND_WEIGHT[item.kind] + frecency(item.id, uses);
}

// ---------------------------------------------------------------- items

function useItems(): Item[] {
  const spaces = useStore(library, (s) => s.spaces);
  const connected = useStore(connection, (s) => s.connected);
  const cards = useStore(dashboard, (s) => s.cards);
  const partialVin = useStore(settings, (s) => s.values.showPartialVin);
  const collapsed = useStore(nav, (s) => s.collapsed);
  const recording = useStore(recorder, (s) => s.active !== null);

  return useMemo(() => {
    const items: Item[] = [];

    for (const page of PAGES) {
      if (page.screen === "agent" && settings.get().values.hideAi) continue;
      items.push({
        id: `page:${page.screen}`,
        kind: "Page",
        title: page.title,
        aliases: page.aliases,
        run: () => openPage(page.screen),
      });
    }

    for (const space of spaces) {
      items.push({
        id: `space:${space.id}`,
        kind: "Space",
        title: space.name,
        accent: ACCENTS[space.accent],
        run: () => openSpace(space.id),
      });
    }

    for (const template of TEMPLATES) {
      items.push({
        id: `template:${template.id}`,
        kind: "Template",
        title: `New Space from ${template.name}`,
        hint: template.description,
        aliases: [template.name],
        run: () => void createAndOpen(template.id),
      });
    }

    items.push({
      id: "action:new-space",
      kind: "Action",
      title: "New Space",
      aliases: ["create space", "add space"],
      run: () => void createAndOpen(),
    });

    if (connected) {
      items.push({
        id: "action:record",
        kind: "Action",
        title: recording ? "Stop recording" : "Record",
        hint: recording ? "Saves it to Recordings" : "Saves the readings on screen, to play back later",
        aliases: ["start recording", "log data"],
        run: () => void (recording ? stopRecording() : startRecording()),
      });
    }
    if (canMark()) {
      items.push({ id: "action:mark", kind: "Action", title: "Mark this moment", hint: "M", aliases: ["marker", "bookmark"], run: markNow });
    }

    // Connecting only opens the adapter, with the choices on the Connection page.
    if (connected) {
      items.push({ id: "action:disconnect", kind: "Action", title: "Disconnect", aliases: ["close adapter"], run: disconnectElm });
      items.push({
        id: "action:scan",
        kind: "Action",
        title: "Scan for trouble codes",
        hint: "Just reads them, never clears",
        aliases: ["read codes", "dtc scan", "check engine"],
        run: () => {
          openPage("view-dtcs");
          scanDtcs();
        },
      });
    } else {
      items.push({
        id: "action:connect",
        kind: "Action",
        title: "Connect",
        hint: connection.get().serialPort ? `${portLabel(connection.get().serialPort)} · change it on the Connection page` : "Select an adapter first",
        aliases: ["open adapter", "elm327"],
        run: () => (connection.get().serialPort ? connectWithChoices() : openPage("connect-settings")),
      });
    }

    items.push({
      id: "action:sidebar",
      kind: "Action",
      title: collapsed ? "Expand sidebar" : "Collapse sidebar",
      hint: `${MOD} B`,
      aliases: ["toggle sidebar"],
      run: toggleCollapsed,
    });

    items.push({
      id: "pref:partial-vin",
      kind: "Preference",
      title: `Show partial VIN: ${partialVin ? "on" : "off"}`,
      hint: partialVin ? "Show the whole VIN again" : "Hide most of your VIN",
      aliases: ["vin privacy", "hide vin"],
      run: () => updateSettings({ showPartialVin: !partialVin }),
    });

    for (const card of cards) {
      items.push({
        id: `reading:${card.name.toLowerCase()}`,
        kind: "Reading",
        title: card.name,
        hint: "Show in Live data",
        run: () => {
          openPage("dashboard");
          ui.set({ searchText: card.name });
        },
      });
    }

    return items;
  }, [spaces, connected, cards, partialVin, collapsed, recording]);
}

/** With nothing typed: recent Spaces, New Space, connecting, and the most used pages. */
function suggestions(items: Item[], uses: ReturnType<typeof loadUses>) {
  const spaces = library.get().spaces;
  const recent = recentSpaces(spaces, 3).map((space) => items.find((item) => item.id === `space:${space.id}`)!);
  const byId = (id: string) => items.find((item) => item.id === id);
  const pages = items
    .filter((item) => item.kind === "Page")
    .sort((a, b) => frecency(b.id, uses) - frecency(a.id, uses))
    .slice(0, 4);
  return [...recent, byId("action:new-space"), byId("action:connect") ?? byId("action:disconnect"), ...pages].filter(
    (item): item is Item => item !== undefined,
  );
}

/** Trouble codes from OBDium's own list, car or no car. */
function useCodeItems(query: string): Item[] {
  const [items, setItems] = useState<Item[]>([]);
  const q = query.trim();
  useEffect(() => {
    if (q.length < 3) {
      setItems([]);
      return;
    }
    let stale = false;
    const timer = setTimeout(async () => {
      const codes = await lookUpCodes(q);
      if (stale) return;
      setItems(
        codes.slice(0, CODES_SHOWN).map((code) => ({
          id: `code:${code.name}`,
          kind: "Code",
          title: code.name,
          hint: hasDescription(code) && !otherMakersMeaning(code) ? codeTitle(code) : "Look up this code",
          run: () => {
            openPage("view-dtcs");
            ui.set({ searchText: code.name });
          },
        })),
      );
    }, 120);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [q]);
  return items;
}

// ---------------------------------------------------------------- palette

const LIMIT = 50;
const SPACES_SHOWN = 6;
const CODES_SHOWN = 6;

export function Palette() {
  const open = useStore(nav, (s) => s.paletteOpen);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (document.querySelector("dialog[open]")) return;
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        nav.set(({ paletteOpen }) => ({ paletteOpen: !paletteOpen }));
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  return open ? <PaletteDialog /> : null;
}

function PaletteDialog() {
  const items = useItems();
  const [query, setQuery] = useState("");
  const codes = useCodeItems(query);
  const [selected, setSelected] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const restoreFocus = useRef<Element | null>(document.activeElement);

  const results = useMemo(() => {
    const uses = loadUses();
    const q = query.trim().toLowerCase();
    if (q === "") return suggestions(items, uses);
    let spacesShown = 0;
    const found = items
      .map((item) => ({ item, score: score(q, item, uses) }))
      .filter((r) => r.score > 0)
      .sort((a, b) => b.score - a.score)
      // A big library would otherwise bury pages, actions and readings
      // under "Battery 2", "Battery 3"...; the library page has the rest.
      .filter((r) => r.item.kind !== "Space" || spacesShown++ < SPACES_SHOWN)
      .slice(0, LIMIT)
      .map((r) => r.item);
    // "P0174" is a code, so codes come first. Words find pages first.
    return /^[pcbu][0-3][0-9a-f]+$/.test(q) ? [...codes, ...found] : [...found, ...codes];
  }, [items, codes, query]);

  useEffect(() => setSelected(0), [query]);
  useEffect(() => input.current?.focus(), []);
  useEffect(() => {
    list.current?.querySelector(`[data-index="${selected}"]`)?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  const close = () => {
    nav.set({ paletteOpen: false });
    (restoreFocus.current as HTMLElement | null)?.focus?.();
  };

  const choose = (item: Item | undefined) => {
    if (!item) return;
    recordUse(item.id);
    nav.set({ paletteOpen: false });
    item.run();
  };

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      setSelected((at) => (results.length === 0 ? 0 : (at + step + results.length) % results.length));
    } else if (event.key === "Enter") {
      event.preventDefault();
      choose(results[selected]);
    } else if (event.key === "Escape") {
      event.preventDefault();
      close();
    }
  };

  return (
    <div className="nv-palette-backdrop" onMouseDown={close}>
      <div
        className="nv-palette"
        role="dialog"
        aria-label="Search OBDium"
        onMouseDown={(event) => event.stopPropagation()}
        onKeyDown={onKeyDown}
      >
        <div className="nv-palette-input">
          <Search size={16} />
          <input
            ref={input}
            value={query}
            placeholder="Search anything"
            spellCheck={false}
            autoComplete="off"
            role="combobox"
            aria-expanded="true"
            aria-controls="nv-palette-list"
            aria-activedescendant={results[selected] ? `nv-opt-${selected}` : undefined}
            onChange={(event) => setQuery(event.target.value)}
          />
          <kbd>Esc</kbd>
        </div>
        <div className="nv-palette-list" id="nv-palette-list" role="listbox" ref={list}>
          {query.trim() === "" && <div className="nv-palette-group">Suggested</div>}
          {results.map((item, index) => (
            <div
              key={item.id}
              id={`nv-opt-${index}`}
              data-index={index}
              role="option"
              aria-selected={index === selected}
              className={"nv-palette-item" + (index === selected ? " on" : "")}
              onMouseMove={() => setSelected(index)}
              onClick={() => choose(item)}
            >
              {item.accent ? <i className="nv-dot" style={{ background: item.accent }} /> : <i className="nv-dot none" />}
              <span className="nv-palette-title">{item.title}</span>
              {item.hint && <span className="nv-palette-hint">{item.hint}</span>}
              <span className="nv-palette-kind">{item.kind}</span>
              {index === selected && <CornerDownLeft size={14} className="nv-palette-enter" />}
            </div>
          ))}
          {results.length === 0 && <div className="nv-palette-empty">Nothing matches “{query.trim()}”.</div>}
        </div>
        <div className="nv-palette-foot">
          <span>
            <kbd>↑</kbd>
            <kbd>↓</kbd> move
          </span>
          <span>
            <kbd>Enter</kbd> open
          </span>
          <span>
            <kbd>{MOD} K</kbd> close
          </span>
        </div>
      </div>
    </div>
  );
}
