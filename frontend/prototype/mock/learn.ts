// A Golf's blocks for the prototype, and learning names on them: the
// engine idles, is revved twice and warms up, at four times real speed, so a
// session settles in under a minute. Some block values are copies of a
// standard reading, the rest are the computer's own.

type Signal = (t: number) => number;

const rpm: Signal = (t) => (t % 40 > 18 && t % 40 < 24 ? 2500 : t % 40 > 30 && t % 40 < 33 ? 3200 : 760) + Math.sin(t * 7) * 15;
const load: Signal = (t) => (rpm(t) > 1500 ? 38 : 21) + Math.sin(t * 3);
const throttle: Signal = (t) => (rpm(t) > 1500 ? 19 : 3.1);
const coolant: Signal = (t) => Math.min(90, 52 + t * 0.6);
const intake: Signal = (t) => 29 + Math.sin(t / 9);
const air: Signal = (t) => rpm(t) * 0.0042 + (load(t) - 20) * 0.2;
const timing: Signal = (t) => (rpm(t) > 1500 ? 24 : 9) + Math.sin(t * 5) * 0.6;
const trim: Signal = (t) => Math.sin(t / 2) * 3;
const volts: Signal = (t) => 14.1 + Math.sin(t) * 0.05;
const o2: Signal = (t) => 0.45 + Math.sin(t * 9) * 0.38;

/** The standard readings, as the backend names them. */
const STANDARD: [string, string, string, Signal][] = [
  ["obd.01.0C#0", "Engine Speed", "RPM", rpm],
  ["obd.01.04#0", "Engine Load", "%", load],
  ["obd.01.11#0", "Throttle Pos.", "%", throttle],
  ["obd.01.0D#0", "Vehicle Speed", "km/h", () => 0],
  ["obd.01.10#0", "MAF Airflow Rate", "g/s", air],
  ["obd.01.0E#0", "Timing Advance", "°", timing],
  ["obd.01.05#0", "Coolant Temp.", "°C", coolant],
  ["obd.01.0F#0", "Intake Air Temp.", "°C", intake],
  ["obd.01.06#0", "Short Term Fuel Trim (Bank 1)", "%", trim],
  ["obd.01.42#0", "Control Module Voltage", "V", volts],
  ["obd.01.33#0", "Absolute Barometric Pressure", "kPa", () => 98],
  ["obd.01.14#0", "O2 Sensor (1) Voltage (1)", "V", o2],
];

/** Engine and gearbox blocks: [block, place, unit, what it is]. */
const BLOCKS: [number, number, number, string, Signal][] = [
  [1, 1, 1, "RPM", rpm],
  [1, 1, 2, "°C", coolant],
  [1, 1, 3, "%", trim],
  [1, 2, 1, "RPM", rpm],
  [1, 2, 2, "%", load],
  [1, 2, 3, "ms", (t) => 2.4 + load(t) / 20],
  [1, 2, 4, "g/s", air],
  [1, 4, 1, "RPM", rpm],
  [1, 4, 2, "V", volts],
  [1, 4, 3, "°C", coolant],
  [1, 4, 4, "°C", intake],
  [1, 5, 1, "RPM", rpm],
  [1, 5, 2, "%", load],
  [1, 5, 3, "km/h", () => 0],
  [1, 6, 1, "RPM", () => 720],
  [1, 6, 2, "%", () => 2.3],
  [1, 6, 3, "°C", intake],
  [1, 6, 4, "%", () => 0.5],
  [1, 7, 1, "%", trim],
  [1, 7, 2, "V", o2],
  [1, 7, 3, "V", (t) => 0.62 + Math.sin(t / 3) * 0.02],
  [1, 7, 4, "", () => 1],
  [1, 12, 1, "A", (t) => 0.4 + Math.sin(t) * 0.1],
  [1, 12, 2, "Ω", () => 66],
  [1, 12, 3, "°C", coolant],
  [1, 16, 1, "°", timing],
  [1, 16, 2, "°", (t) => -(Math.sin(t * 3) + 1) * 1.5],
  [1, 16, 3, "°", (t) => -(Math.sin(t * 2) + 1) * 1.2],
  [1, 16, 4, "%", throttle],
  [1, 22, 1, "°C", (t) => coolant(t) + 6],
  [1, 22, 2, "%", (t) => 12 + Math.sin(t / 4) * 9],
  [1, 22, 3, "kPa", () => 98.4],
  [2, 3, 1, "RPM", rpm],
  [2, 3, 2, "RPM", (t) => rpm(t) * 0.97],
  [2, 3, 3, "RPM", () => 0],
  [2, 6, 1, "A", () => 0.1],
  [2, 6, 2, "A", (t) => 0.4 + Math.sin(t / 2) * 0.3],
  [2, 6, 3, "°C", (t) => 40 + t * 0.2],
];

const id = (computer: number, block: number, place: number) =>
  `mfr.200-20${computer}.21${block.toString(16).toUpperCase().padStart(2, "0")}.${(place - 1) * 24}-24`;

const round = (value: number) => Math.round(value * 100) / 100;

/** What a check finds in the blocks. */
export function blockAnswers() {
  return BLOCKS.map(([computer, block, place, unit, of]) => ({ id: id(computer, block, place), value: { value: round(of(0)), unit, text: null } }));
}

type Send = (event: string, payload: unknown, delay?: number) => void;

let run = 0;
let wanted = new Set<string>();

export const learnHandlers = (send: Send): Record<string, (payload: unknown) => void> => ({
  "learn-names": (payload) => {
    wanted = new Set((payload as { ids: string[] }).ids);
    const this_run = ++run;
    const began = Date.now();
    const told = new Set<string>();
    let step = 0;
    let rounds = 0;
    const tick = () => {
      if (this_run !== run) return;
      const blocks = [...new Set(BLOCKS.filter(([c, b, p]) => wanted.has(id(c, b, p))).map(([c, b]) => `${c}.${b}`))];
      const at = (Date.now() - began) * 4;
      const t = at / 1000;
      const samples: { id: string; value: number; unit: string; at: number }[] = [];
      const names: [string, string][] = [];
      if (blocks.length) {
        const which = blocks[step % blocks.length];
        for (const [c, b, p, unit, of] of BLOCKS) if (`${c}.${b}` === which) samples.push({ id: id(c, b, p), value: round(of(t)), unit, at });
        for (const index of [step % 6, 6 + (step % (STANDARD.length - 6))]) {
          const [sid, card, unit, of] = STANDARD[index];
          if (!told.has(sid)) (told.add(sid), names.push([sid, card]));
          samples.push({ id: sid, value: round(of(t)), unit, at: at + 30 });
        }
        step++;
        if (step % blocks.length === 0) rounds++;
      }
      send("learn-progress", { samples, rounds, names, finished: false, problem: null });
      setTimeout(tick, 70);
    };
    setTimeout(tick, 200);
  },
  "learn-wanted": (payload) => {
    wanted = new Set((payload as { ids: string[] }).ids);
  },
  "stop-learn": () => {
    run++;
    send("learn-progress", { samples: [], rounds: 0, names: [], finished: true, problem: null }, 50);
  },
});
