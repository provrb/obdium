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

const WINDOWS = [60, 300, 600];
/** The choices, with the one in use even if a file asked for another. */
export const WINDOW_OPTIONS = (current: number) =>
  (WINDOWS.includes(current) ? WINDOWS : [current, ...WINDOWS].sort((a, b) => a - b)).map((seconds) => ({
    value: String(seconds),
    label: seconds % 60 ? `${seconds} s` : `${seconds / 60} min`,
  }));

/** A history as one value a second for the seconds up to `end` (in seconds),
 *  from its first value on. A gap stays a gap. */
export function perSecond(samples: readonly { t: number; v: number | null }[], end: number, window: number, interval = 1000) {
  const points: { t: number; v: number | null }[] = [];
  if (!samples.length) return points;
  const longest = Math.max(3000, interval * 2.5);
  let i = -1;
  for (let second = Math.max(end - window, Math.floor(samples[0].t / 1000)); second <= end; second++) {
    // Up to the end of that second, or the first one would be empty.
    while (i + 1 < samples.length && samples[i + 1].t < (second + 1) * 1000) i++;
    const last = samples[i];
    points.push({ t: second * 1000, v: last && second * 1000 - last.t <= longest ? last.v : null });
  }
  return points;
}
