// What OBDium is saying to the car, live, under the check's progress bar: a
// dubbed transcript, one exchange at a time, like the dubs people make of a
// dial-up modem. OBDium asks, a beat, and the computer answers; the last
// exchange stays faintly above.

import { useEffect, useState } from "react";
import { useStore } from "../lib/store";
import { chatter, type Exchange } from "../state/chatter";

/** Line noise: what an exact answer looks like before it settles. */
const NOISE = "0123456789ABCDEF#%&*/\\<>=~";
const SETTLES = 380;

/** `text` with its first `settled` letters as they are, and the rest noise. */
export function noisy(text: string, settled: number, random = Math.random): string {
  return [...text].map((c, i) => (i < settled || c === " " ? c : NOISE[Math.floor(random() * NOISE.length)])).join("");
}

const stillPlease = () => typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Comes in as noise and settles left to right, like data off the line. */
function Decoding({ text }: { text: string }) {
  const [shown, setShown] = useState(() => (stillPlease() ? text : noisy(text, 0)));
  useEffect(() => {
    if (stillPlease()) return;
    const began = performance.now();
    let frame = requestAnimationFrame(function tick(now) {
      const settled = Math.floor(((now - began) / SETTLES) * text.length);
      setShown(settled >= text.length ? text : noisy(text, settled));
      if (settled < text.length) frame = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(frame);
  }, [text]);
  return <>{shown}</>;
}

function Turn({ who, children, className }: { who: string; children: React.ReactNode; className: string }) {
  return (
    <div className={`check-chatter-turn ${className}`}>
      <span className="check-chatter-who">{who}</span>
      <span className="check-chatter-said">{children}</span>
    </div>
  );
}

function Lines({ line, last }: { line: Exchange; last: boolean }) {
  const kind = [line.outcome, line.exact && "exact", !line.answered && "waiting", !last && "past"].filter(Boolean).join(" ");
  return (
    <div className={`check-chatter-exchange ${kind}`}>
      <Turn who="OBDium" className="ours">
        {line.asked}
      </Turn>
      <Turn who={line.speaker} className="theirs">
        {!line.answered ? (
          <span className="check-chatter-pause" aria-label="…">
            <i>.</i>
            <i>.</i>
            <i>.</i>
          </span>
        ) : (
          <>
            {line.lead && <span className="check-chatter-lead">{line.lead} </span>}
            {line.exact ? <span className="check-chatter-exact">{last ? <Decoding text={line.heard} /> : line.heard}</span> : line.heard}
          </>
        )}
      </Turn>
    </div>
  );
}

export function CheckChatter() {
  const lines = useStore(chatter, (s) => s.lines);
  if (lines.length === 0) return null;
  return (
    <div className="check-chatter" role="log" aria-live="off" aria-label="What OBDium is saying to the car">
      {lines.map((line, place) => (
        <Lines key={line.id} line={line} last={place === lines.length - 1} />
      ))}
    </div>
  );
}
