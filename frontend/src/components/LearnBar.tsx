// Learning names, as it goes: one bar in four colours (learned, waiting for
// the car to change, no standard match, not settled yet), what to do next,
// and once over, what it found.

import { Lightbulb } from "lucide-react";
import { useEffect, useState } from "react";
import { useStore } from "../lib/store";
import { forgetLearned, learning, tally } from "../state/learn";
import { RollingNumber } from "./RollingNumber";

const clock = (ms: number) => {
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
};

export function LearnBar() {
  const { session, verdicts, learned, last, tip, problem } = useStore(learning, (s) => s);
  const [, tick] = useState(0);
  useEffect(() => {
    if (!session) return;
    const timer = setInterval(() => tick((n) => n + 1), 1000);
    return () => clearInterval(timer);
  }, [session]);

  const kept = Object.keys(learned).length;
  if (!session) {
    if (!last && !problem && kept === 0) return null;
    return (
      <div className="learn-bar over" role="status">
        <div className="learn-line">
          <span>
            {problem ??
              (last
                ? last.named
                  ? `Learned ${last.named} new name${last.named === 1 ? "" : "s"} in ${last.minutes} min.`
                  : "Nothing new this time. A drive or a cold start gives it more to go on."
                : "")}{" "}
            {kept > 0 && (
              <span className="learn-kept">
                {kept} name{kept === 1 ? "" : "s"} learned on this car.
              </span>
            )}
          </span>
          {kept > 0 && (
            <button className="learn-forget" onClick={forgetLearned} title="Back to the published names">
              Forget learned names
            </button>
          )}
        </div>
      </div>
    );
  }

  const counts = tally(verdicts);
  const total = Math.max(verdicts.size, 1);
  const parts = [
    { id: "named", n: counts.named, label: "learned" },
    { id: "maybe", n: counts.maybe, label: "need the car to change" },
    { id: "none", n: counts.none, label: "no standard twin" },
  ];
  return (
    <div className="learn-bar" role="status" aria-live="polite">
      <div className="learn-line">
        <span className="learn-title">
          <span className="learn-pulse" />
          Learning names <span className="learn-clock">{clock(Date.now() - session.started)}</span>
        </span>
        <span className="learn-round">
          {session.rounds === 0
            ? "Reading every block once"
            : session.reading
              ? `Re-reading ${session.reading} block${session.reading === 1 ? "" : "s"} not settled yet`
              : "All settled. Stop whenever you like."}
        </span>
      </div>
      <div className="learn-meter" role="progressbar" aria-valuemin={0} aria-valuemax={total} aria-valuenow={counts.named + counts.none}>
        {parts.map((part) => (
          <span key={part.id} className={`learn-fill ${part.id}`} style={{ width: `${(part.n / total) * 100}%` }} />
        ))}
      </div>
      <div className="learn-legend">
        {parts.map((part) => (
          <span key={part.id} className={part.n ? "" : "zero"}>
            <i className={`learn-key ${part.id}`} />
            <b>
              <RollingNumber value={part.n} />
            </b>{" "}
            {part.label}
          </span>
        ))}
        <span className={counts.waiting ? "" : "zero"}>
          <i className="learn-key waiting" />
          <b>
            <RollingNumber value={counts.waiting} />
          </b>{" "}
          still reading
        </span>
      </div>
      {tip && (
        <div className="learn-tip">
          <Lightbulb size={14} strokeWidth={2} />
          {tip}
        </div>
      )}
    </div>
  );
}
