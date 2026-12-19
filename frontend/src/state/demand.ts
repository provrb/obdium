// Tells the backend which readings are on screen, so it asks the car for
// those and nothing else. Only source ids cross the bridge.

import { createStore } from "../lib/store";
import { emit } from "../tauri";
import { connection } from "./connection";
import { dashboard, type Card } from "./readings";
import { ui, type ScreenId } from "./ui";

export const onScreen = createStore({
  /** The open Space's readings. */
  space: [] as string[],
  /** The readings on open graphs. They keep their history on other screens. */
  graphs: [] as string[],
  /** Readings with an alert, asked for whatever is open. */
  alerts: [] as string[],
  /** The readings opened since the recording being made started. It keeps the
   *  others too, read less often. Null: not recording. */
  recording: null as string[] | null,
  /** Maker readings the user put on Live data (maker.ts). */
  maker: [] as string[],
  /** Lists over a screen that show every reading's value (Add widget). */
  lists: 0,
});

export interface Demand {
  all: boolean;
  sources: string[];
  skip: string[];
  maker: string[];
  /** Read everything, as often as there is time for. */
  record: boolean;
}

export function demandFor(
  screen: ScreenId,
  paused: boolean,
  cards: Pick<Card, "source" | "dimmed">[],
  { space, graphs, alerts, recording, lists, maker }: ReturnType<typeof onScreen.get>,
): Demand {
  // The Connection page counts as Live data, so the first readings are there
  // by the time you open it.
  const listed = !paused && ["dashboard", "graphs", "connect-settings"].includes(screen);
  const sources = new Set([...(screen === "space" ? space : []), ...(paused ? [] : graphs), ...alerts, ...(recording ?? [])]);

  // One request can fill several cards. It is only skipped when all of them
  // are stopped, and only where the cards are what is on screen.
  const skip = new Set<string>();
  if (screen === "dashboard") {
    for (const card of cards) if (card.source && card.dimmed) skip.add(card.source);
    for (const card of cards) if (card.source && !card.dimmed) skip.delete(card.source);
  }
  return { all: listed || lists > 0, sources: [...sources].sort(), skip: [...skip].sort(), maker, record: recording !== null };
}

let sent = "";
function send() {
  const { cards, paused } = dashboard.get();
  const demand = demandFor(ui.get().screen, paused, cards, onScreen.get());
  const next = JSON.stringify(demand);
  if (next === sent) return;
  sent = next;
  emit("demand", demand);
}

ui.subscribe(send);
dashboard.subscribe(send);
onScreen.subscribe(send);

// Said again for every connection, in case the last one was missed.
let wasConnected = false;
connection.subscribe(() => {
  const { connected } = connection.get();
  if (connected && !wasConnected) {
    sent = "";
    send();
  }
  wasConnected = connected;
});

/** For a list that shows live values while it is open. */
export function showList() {
  onScreen.set(({ lists }) => ({ lists: lists + 1 }));
  return () => onScreen.set(({ lists }) => ({ lists: lists - 1 }));
}
