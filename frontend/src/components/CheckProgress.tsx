// How far checking the car is: the bar of the I/M readiness screen in two
// parts, each with its own. The main readings fill theirs within seconds, so
// there is something to see long before the rest is done.

import { useEffect, useState } from "react";
import { useStore } from "../lib/store";
import { chatter } from "../state/chatter";
import { maker, type Check } from "../state/maker";
import { CheckChatter } from "./CheckChatter";
import { RollingNumber } from "./RollingNumber";

/** Said only once there is enough to tell from. */
export function timeLeft(done: number, total: number, elapsed: number): string {
  if (done < 5 || elapsed < 2000) return "";
  const seconds = ((elapsed / done) * (total - done)) / 1000;
  if (seconds < 10) return "A few seconds left";
  if (seconds < 50) return `About ${Math.ceil(seconds / 10) * 10} seconds left`;
  if (seconds < 90) return "About a minute left";
  return `About ${Math.round(seconds / 60)} minutes left`;
}

/** How full each part is, and how wide. The first is never too narrow to see
 *  it move, however long the rest is. */
export function parts({ done, total, first }: Pick<Check, "done" | "total" | "first">) {
  const rest = total - first;
  const list = [
    { id: "main", name: "Main readings", full: first ? Math.min(done / first, 1) : 0, share: Math.max(first / total, 0.3) },
    { id: "rest", name: "Everything else", full: rest ? Math.max(done - first, 0) / rest : 0, share: Math.min(rest / total, 0.7) },
  ];
  return list.filter((part) => (part.id === "main" ? first > 0 : rest > 0));
}

/** How long a finished one stays. */
const STAYS = 1400;

export function CheckProgress() {
  const check = useStore(maker, (s) => s.check);
  const ended = useStore(maker, (s) => s.ended);
  const talking = useStore(chatter, (s) => s.lines.length > 0) && Boolean(check);
  const [, redraw] = useState(0);

  const left = ended ? ended.at + STAYS - Date.now() : 0;
  useEffect(() => {
    if (left <= 0) return;
    const timer = setTimeout(() => redraw((n) => n + 1), left);
    return () => clearTimeout(timer);
  }, [ended]);

  const shown = check ?? (left > 0 ? ended!.check : null);
  if (!shown || shown.total === 0) return null;

  const { done, total, first, found, started } = shown;
  const elapsed = Date.now() - started;
  // The fill takes as long to get somewhere as the next reply takes to come,
  // so it keeps moving instead of jumping and waiting.
  const pace = check ? Math.min(Math.max((elapsed / Math.max(done, 1)) * 1.2, 200), 1500) : 350;
  const mainDone = first > 0 && done >= first && done < total;

  return (
    <div className={check ? "check-progress" : "check-progress over"}>
      <div
        className="check-progress-bars"
        role="progressbar"
        aria-label="Checking your car"
        aria-valuemin={0}
        aria-valuemax={total}
        aria-valuenow={done}
      >
        {parts(shown).map(({ id, name, full, share }) => (
          <div key={id} className={full >= 1 ? "check-progress-part full" : "check-progress-part"} style={{ flexGrow: share }}>
            <div className="check-progress-name">{name}</div>
            <div className="readiness-progress">
              <div className="readiness-progress-fill" style={{ width: `${full * 100}%`, transitionDuration: `${Math.round(pace)}ms` }} />
            </div>
          </div>
        ))}
      </div>
      <div className="check-progress-line">
        {/* While the car is being talked to, the talk takes the count's place. */}
        {talking ? (
          <CheckChatter />
        ) : (
          <span>
            <b>
              <RollingNumber value={found} />
            </b>{" "}
            found
            {mainDone && ". You can stop now and keep these."}
          </span>
        )}
        <span className={talking ? "check-progress-count" : undefined}>
          {talking && (
            <>
              <b>
                <RollingNumber value={found} />
              </b>{" "}
              found{check && timeLeft(done, total, elapsed) ? " · " : ""}
            </>
          )}
          {check ? timeLeft(done, total, elapsed) : "Done"}
        </span>
      </div>
    </div>
  );
}
