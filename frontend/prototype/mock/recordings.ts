// Recordings in the browser preview: kept in memory, gone on reload. The
// desktop app writes them to disk (backend/src/recordings.rs).

interface Card {
  source?: string;
  name: string;
  unit: string;
  value: number;
  text?: string;
}

interface MockSeries {
  source: string;
  name: string;
  t: number[];
  v: (number | null)[];
  units: [number, string][];
  words: Record<string, string>;
}

interface Entry {
  recording: Record<string, unknown> & { id: string; markers: unknown[] };
  series: Map<string, MockSeries>;
}

export function createMockRecordings() {
  const all: Entry[] = [];
  let active: { entry: Entry; started: number } | null = null;

  const find = (id: unknown) => {
    const entry = all.find((one) => one.recording.id === id);
    if (!entry) throw "That recording isn't there any more.";
    return entry;
  };

  const finish = () => {
    if (!active) return null;
    const { entry, started } = active;
    active = null;
    Object.assign(entry.recording, { lengthMs: Math.round(performance.now() - started), readings: entry.series.size, finished: true });
    return { ...entry.recording };
  };

  return {
    finish,
    card(card: Card) {
      if (!active) return;
      const t = Math.round(performance.now() - active.started);
      const { series } = active.entry;
      const noData = card.unit === "NO DATA";
      let one = series.get(card.name);
      if (!one) {
        if (noData) return;
        series.set(card.name, (one = { source: card.source ?? "", name: card.name, t: [], v: [], units: [], words: {} }));
      }
      if (!noData && one.units.at(-1)?.[1] !== card.unit) one.units.push([one.t.length, card.unit]);
      if (card.text) one.words[String(card.value)] = card.text;
      one.t.push(t);
      one.v.push(noData ? null : card.value);
    },
    /** Undefined: not a command about recordings. */
    async invoke(command: string, args: Record<string, unknown> = {}, example = false): Promise<{ value: unknown } | undefined> {
      switch (command) {
        case "recording_start": {
          const recording = {
            version: 1,
            id: crypto.randomUUID(),
            name: "",
            startedAt: new Date().toISOString(),
            car: args.car,
            carId: args.carId,
            example,
            lengthMs: 0,
            readings: 0,
            markers: [],
            finished: false,
          };
          const entry: Entry = { recording, series: new Map() };
          all.unshift(entry);
          active = { entry, started: performance.now() };
          return { value: { ...recording } };
        }
        case "recording_stop":
          return { value: finish() };
        case "recordings_list":
          return { value: all.filter((one) => one !== active?.entry).map((one) => ({ ...one.recording })) };
        case "recording_load": {
          const { recording, series } = find(args.id);
          return { value: { recording: { ...recording }, series: [...series.values()] } };
        }
        case "recording_rename": {
          const { recording } = find(args.id);
          recording.name = String(args.name).trim();
          return { value: { ...recording } };
        }
        case "recording_set_markers":
          find(args.id).recording.markers = args.markers as unknown[];
          return { value: undefined };
        case "recording_delete":
          all.splice(all.indexOf(find(args.id)), 1);
          return { value: undefined };
      }
    },
  };
}
