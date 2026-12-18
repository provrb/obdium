// Live readings from the backend's update-card events: the OBD Overview's
// cards, and the latest value of everything the Graphs screen can plot.

import { createStore } from "../lib/store";
import { connection } from "./connection";
import { listen } from "../tauri";

export interface Card {
  name: string;
  value: number;
  unit: string;
  /** Clicked to stop it updating; dimmed cards sit at the end. */
  dimmed: boolean;
}

export interface Reading {
  /** Upper case: the key graphs and search use. */
  name: string;
  /** The name and unit as the backend sent them, for display. */
  label: string;
  unitLabel: string;
  /** Null when the vehicle sent no data for it. */
  value: number | null;
  unit: string;
}

export const dashboard = createStore({
  cards: [] as Card[],
  paused: false,
});

export const graphReadings = createStore({
  /** By upper-case name. */
  readings: new Map<string, Reading>(),
});

let lastLink = "";
connection.subscribe(() => {
  const { connected, vehicleQuiet, demo } = connection.get();
  const link = [connected, vehicleQuiet, demo].join("/");
  if (lastLink && link !== lastLink) {
    dashboard.set({ cards: [], paused: false });
    graphReadings.set({ readings: new Map() });
  }
  lastLink = link;
});

interface CardPayload {
  name: string;
  value: number;
  unit: string;
}

const sameName = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

listen<CardPayload>("update-card", (payload) => {
  if (dashboard.get().paused) return;

  const { cards } = dashboard.get();
  const index = cards.findIndex((card) => sameName(card.name, payload.name));
  if (index === -1) {
    dashboard.set({ cards: [...cards, { ...payload, dimmed: false }] });
  } else if (!cards[index].dimmed) {
    const next = cards.slice();
    next[index] = { ...cards[index], value: payload.value, unit: payload.unit };
    dashboard.set({ cards: next });
  }

  updateGraphReading(payload);
});

// A reading joins the Graphs list the first time real data arrives for it,
// so everything listed can be graphed.
function updateGraphReading(payload: CardPayload) {
  const name = payload.name?.trim().toUpperCase();
  if (!name) return;

  const unit = (payload.unit ?? "").toUpperCase();
  const hasData = unit !== "NO DATA";
  const readings = graphReadings.get().readings;
  if (!readings.has(name) && !hasData) return;

  const next = new Map(readings);
  next.set(name, {
    name,
    label: payload.name.trim(),
    unitLabel: hasData ? (payload.unit ?? "").trim() : "",
    value: hasData ? payload.value : null,
    unit: hasData ? unit : "",
  });
  graphReadings.set({ readings: next });
}

export function togglePaused() {
  dashboard.set(({ paused }) => ({ paused: !paused }));
}

export function clearCards() {
  dashboard.set({ cards: [] });
}

/** Clicking a card stops it updating and moves it to the end; again undoes it. */
export function toggleDimmed(name: string) {
  const { cards } = dashboard.get();
  const card = cards.find((c) => c.name === name);
  if (!card) return;
  const rest = cards.filter((c) => c !== card);
  dashboard.set({
    cards: card.dimmed ? [{ ...card, dimmed: false }, ...rest] : [...rest, { ...card, dimmed: true }],
  });
}

export function removeCard(name: string) {
  dashboard.set(({ cards }) => ({ cards: cards.filter((card) => !sameName(card.name, name.trim())) }));
}
