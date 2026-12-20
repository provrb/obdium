// What OBDium is saying to the car, live, under the check's progress bar: a
// few lines of a two-voice conversation that scrolls quietly by.

import { useStore } from "../lib/store";
import { chatter } from "../state/chatter";

export function CheckChatter() {
  const lines = useStore(chatter, (s) => s.lines);
  if (lines.length === 0) return null;
  return (
    <ol className="check-chatter" role="log" aria-live="off" aria-label="What OBDium is saying to the car">
      {lines.map((line, place) => (
        <li key={line.id} className={`check-chatter-line ${line.outcome}${line.exact ? " exact" : ""}`} data-age={lines.length - 1 - place}>
          <span className="check-chatter-asked">{line.asked}</span>
          <span className="check-chatter-heard">{line.heard}</span>
        </li>
      ))}
    </ol>
  );
}
