// What OBDium is saying to the car, live, in the line under the check's
// progress bar: a dubbed transcript, one exchange at a time, like the dubs
// people make of a dial-up modem. OBDium asks, a beat, and the computer
// answers.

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

function Lines({ line }: { line: Exchange }) {
  const kind = [line.outcome, line.exact && "exact", !line.answered && "waiting"].filter(Boolean).join(" ");
  return (
    <span className={`check-chatter-exchange ${kind}`}>
      <span className="check-chatter-who">OBDium</span>
      <span className="check-chatter-said ours">{line.asked}</span>
      <span className="check-chatter-who">{line.speaker}</span>
      <span className="check-chatter-said theirs">
        {!line.answered ? (
          <span className="check-chatter-pause" aria-label="…">
            <i>.</i>
            <i>.</i>
            <i>.</i>
          </span>
        ) : (
          <>
            {line.lead && <span className="check-chatter-lead">{line.lead} </span>}
            {line.exact ? (
              <span className="check-chatter-exact">
                <Decoding text={line.heard} />
              </span>
            ) : (
              line.heard
            )}
          </>
        )}
      </span>
    </span>
  );
}

/** The exchange playing now, on one line: it takes the place of the count
 *  under the bar, so nothing on the page moves for it. */
export function CheckChatter() {
  const line = useStore(chatter, (s) => s.lines.at(-1));
  if (!line) return null;
  return (
    <span className="check-chatter" role="log" aria-live="off" aria-label="What OBDium is saying to the car">
      <Lines key={line.id} line={line} />
    </span>
  );
}
