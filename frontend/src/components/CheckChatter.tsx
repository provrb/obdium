// What OBDium is saying to the car, in the line under the check's progress bar, one exchange
// at a time.

import { useStore } from "../lib/store";
import { chatter, type Exchange } from "../state/chatter";

function Lines({ line }: { line: Exchange }) {
  const kind = [line.outcome, line.exact && "exact", !line.answered && "waiting"].filter(Boolean).join(" ");
  return (
    <span className={`check-chatter-exchange ${kind}`}>
      <span className="check-chatter-who">OBDium</span>
      <span className="check-chatter-said ours">{line.asked}</span>
      <span className="check-chatter-who">{line.speaker}</span>
      <span className="check-chatter-said theirs">
        {!line.answered ? (
          <span className="check-chatter-pause">…</span>
        ) : (
          <>
            {line.lead && <span className="check-chatter-lead">{line.lead} </span>}
            {line.exact ? (
              <span className="check-chatter-exact">{line.heard}</span>
            ) : (
              line.heard
            )}
          </>
        )}
      </span>
    </span>
  );
}

/** Takes the place of the count under the bar, so nothing on the page moves for it. */
export function CheckChatter() {
  const line = useStore(chatter, (s) => s.lines.at(-1));
  if (!line) return null;
  return (
    <span className="check-chatter" role="log" aria-live="off" aria-label="What OBDium is saying to the car">
      <Lines key={line.id} line={line} />
    </span>
  );
}
