// What OBDium is saying to the car, live, under the check's progress bar: a
// dubbed transcript, one exchange at a time. OBDium asks, a beat, and the
// computer answers; the last exchange stays faintly above.

import { useStore } from "../lib/store";
import { chatter, type Exchange } from "../state/chatter";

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
        {line.answered ? line.heard : <span className="check-chatter-pause">…</span>}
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
