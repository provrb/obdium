import type { Sample } from "./telemetry";

/** Only trim time before the first reading. Gaps between readings and
 *  time since the last reply remain visible on the shared time axis. */
export function graphSpan(now: number, requested: number, series: readonly (readonly Sample[])[]) {
  let start = now;
  for (const samples of series) {
    const first = samples.find(s => s.v !== null);
    if (first) start = Math.min(start, first.t);
  }
  return Math.min(requested, Math.max(1000, now - start));
}
