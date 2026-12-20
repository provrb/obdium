// What OBDium is saying to the car while a check runs, in plain words, and
// what the car says back: "Engine, who are you?" "07K 906 055 CL". Like
// someone dubbing the sound of a dial-up modem. The backend says what each
// request was (backend/src/bridge/chatter.rs); the words are made here.
//
// A car answers far faster than anyone reads, so it is played one exchange
// at a time, with a beat before each answer. What comes meanwhile waits: who
// a computer is and its faults all of it, in turn, and of the rest only the
// latest.

import { createStore } from "../lib/store";
import { listen } from "../tauri";
import { computerName, computersOf } from "./computers";
import { maker, type CarReadings } from "./maker";

/** What was just asked, and how it went, as the backend tells it. */
export interface Said {
  /** The computer's address: "7E0", or "01" for one spoken to the VW way. */
  to: string;
  ask: "who" | "faults" | "block" | "reading";
  block?: number | null;
  reading?: string | null;
  outcome: "answered" | "refused" | "silent";
  /** What it said, short: only for who it is and its faults. */
  text?: string | null;
}

export interface Exchange {
  id: number;
  /** Who answers: the computer's name */
  speaker: string;
  /** OBDium's line */
  asked: string;
  /** The car's */
  heard: string;
  /** The answer has come: before that, the car's line is a pause. */
  answered: boolean;
  outcome: Said["outcome"];
  /** The car's line is what it said, word for word. */
  exact: boolean;
}

/** How many exchanges are kept to show: the one playing and the last. */
export const KEPT = 2;
/** The beat before the answer, then how long it stays before the next. */
export const PAUSE = 420;
export const HOLD = 650;

/** "Oil temperature" reads as "oil temperature" mid-sentence, but "ABS pump"
 *  stays as it is. */
const midSentence = (words: string) => (/^[A-Z][a-z]/.test(words) ? words[0].toLowerCase() + words.slice(1) : words);

/** Computers the app has no name for go by what their readings are about,
 *  as on the Computers screen. */
let names: { car: CarReadings | null; byAddress: Map<string, string> } = { car: null, byAddress: new Map() };
function nameOf(address: string): string {
  const known = computerName(address);
  if (known) return known;
  const { car } = maker.get();
  if (names.car !== car) {
    const byAddress = new Map(computersOf(car, null).flatMap((computer) => computer.addresses.map((one) => [one, computer.name] as const)));
    names = { car, byAddress };
  }
  return names.byAddress.get(address) ?? `Computer ${address}`;
}

export function askedLine({ to, ask, block, reading }: Said): string {
  const name = nameOf(to);
  switch (ask) {
    case "who":
      return `${name}, who are you?`;
    case "faults":
      return `${name}, any faults?`;
    case "block":
      return block != null ? `${name}, block ${block}?` : `${name}, your values?`;
    case "reading": {
      if (!reading) return `${name}, a reading?`;
      // "Engine, engine oil temperature?" says the engine twice.
      const own = reading.toLowerCase().startsWith(`${name.toLowerCase()} `) ? reading.slice(name.length + 1) : reading;
      return `${name}, ${midSentence(own)}?`;
    }
  }
}

export function heardLine({ outcome, text }: Said): string {
  if (outcome === "silent") return "(no answer)";
  if (outcome === "refused") return "Don't have that";
  return text || "Here it is";
}

let next = 0;

/** The exchanges once this one starts: the newest last, still unanswered. */
export function heard(lines: Exchange[], said: Said): Exchange[] {
  const exact = said.outcome === "answered" && Boolean(said.text);
  const line = { id: ++next, speaker: nameOf(said.to), asked: askedLine(said), heard: heardLine(said), answered: false, outcome: said.outcome, exact };
  return [...lines, line].slice(-KEPT);
}

/** What waits to be played: what computers said about themselves, in
 *  turn, and the latest of the rest. */
export interface Waiting {
  telling: Said[];
  latest: Said | null;
}
/** How many of those that tell something can wait, so it doesn't lag far. */
const TELLING = 4;

export function wait({ telling, latest }: Waiting, said: Said): Waiting {
  if (said.outcome === "answered" && said.text) return { telling: [...telling, said].slice(-TELLING), latest };
  return { telling, latest: said };
}

/** The next to play, and what is left waiting. */
export function nextUp({ telling, latest }: Waiting): [Said | null, Waiting] {
  if (telling.length) return [telling[0], { telling: telling.slice(1), latest }];
  return [latest, { telling, latest: null }];
}

export const chatter = createStore<{ lines: Exchange[] }>({ lines: [] });

const NONE: Waiting = { telling: [], latest: null };
let waiting = NONE;
let timers: ReturnType<typeof setTimeout>[] = [];
let playing = false;

function play(said: Said) {
  playing = true;
  chatter.set(({ lines }) => ({ lines: heard(lines, said) }));
  const id = next;
  timers = [
    setTimeout(() => chatter.set(({ lines }) => ({ lines: lines.map((line) => (line.id === id ? { ...line, answered: true } : line)) })), PAUSE),
    setTimeout(() => {
      playing = false;
      const [after, rest] = nextUp(waiting);
      waiting = rest;
      if (after) play(after);
    }, PAUSE + HOLD),
  ];
}

listen<{ said?: Said | null; finished?: boolean }>("maker-check", ({ said, finished }) => {
  // The last line finishes, but what waits would come after the end.
  if (finished) waiting = NONE;
  if (finished || !said || !maker.get().check) return;
  if (playing) waiting = wait(waiting, said);
  else play(said);
});

// A new check starts a new conversation.
let checking = false;
maker.subscribe(() => {
  const now = Boolean(maker.get().check);
  if (now && !checking) {
    timers.forEach(clearTimeout);
    timers = [];
    waiting = NONE;
    playing = false;
    chatter.set({ lines: [] });
  }
  checking = now;
});
