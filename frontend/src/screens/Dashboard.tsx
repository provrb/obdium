import { AddReading } from "../../prototype/space/AddReading";
import { sourceInfo } from "../../prototype/space/sources";
import { isRecorded, seriesKey, unitOf, valueThen, view } from "../../prototype/space/telemetry";
import { memo, useEffect, useState, type CSSProperties } from "react";
import { scrollFade } from "../lib/scrollFade";
import { NotConnected } from "../components/NotConnected";
import { useStore } from "../lib/store";
import { connection } from "../state/connection";
import { clearCards, dashboard, toggleDimmed, togglePaused, type Card } from "../state/readings";
import { reportMatches, useSearchQuery } from "../state/ui";
import { Screen } from "./Screen";

const quietButton = { backgroundColor: "var(--raised-3)", width: 105, marginTop: -5 };

/** A card as it was at the moment being looked at. */
function pastCard(card: Card): Card {
  const key = seriesKey(card.name);
  const value = valueThen(key);
  if (value === null) return { ...card, value: 0, unit: "NO DATA", text: undefined };
  return { ...card, value, unit: card.unit.toLowerCase() === "no data" ? unitOf(key) : card.unit, text: sourceInfo(key)?.states?.[value] };
}

export function Dashboard() {
  const live = useStore(dashboard, (s) => s.cards);
  const at = useStore(view, (s) => s.at);
  // A recording fills the cards itself.
  const cards = at === null || isRecorded() ? live : live.map(pastCard);
  const paused = useStore(dashboard, (s) => s.paused);
  const connected = useStore(connection, (s) => s.connected);
  const query = useSearchQuery("dashboard");

  const [showEmpty, setShowEmpty] = useState(false);
  const reported = cards.filter((card) => card.reported);
  const empty = cards.filter((card) => !card.reported);
  const isMatch = (card: Card) => card.name.toUpperCase().includes(query);
  const matches = cards.filter(isMatch).length;
  useEffect(() => reportMatches("dashboard", matches), [matches, query]);

  return (
    <Screen id="dashboard">
      <div id="dashboard-header" className="screen-label">
        Live data
      </div>
      <div className="connection-details">Current readings from your vehicle</div>
      <div className="button-row" style={{ marginBottom: 20 }}>
        <div className="btn" id="obd-pause" style={quietButton} onClick={togglePaused}>
          {paused ? "Resume" : "Pause"}
        </div>
        <div className="btn" id="obd-clear" style={quietButton} onClick={clearCards}>
          Clear
        </div>
      </div>

      {!connected && at === null && cards.length === 0 && <NotConnected>Connect to your car to see its live readings.</NotConnected>}
      <div className="grid fades" id="dashboard-cards" ref={scrollFade} style={{ display: "grid" }}>
        {reported.map((card) => (
          <ReadingCard key={card.name} card={card} hidden={!isMatch(card)} />
        ))}
        {/* Most cars report only some of these. A search looks through them too. */}
        {empty.length > 0 && query === "" && (
          <div className="no-data-row">
            <button type="button" className="agent-small-btn" aria-expanded={showEmpty} onClick={() => setShowEmpty(!showEmpty)}>
              {`${showEmpty ? "Hide" : "Show"} ${empty.length} ${empty.length === 1 ? "reading" : "readings"} with no data`}
            </button>
          </div>
        )}
        {(showEmpty || query !== "") && empty.map((card) => <ReadingCard key={card.name} card={card} hidden={!isMatch(card)} />)}
      </div>
    </Screen>
  );
}

/** About how wide "66700 KPA" is, in ems of the number's own size (digits are
 *  Montserrat bold, the unit is 0.42 as big). Lets the line shrink to fit its
 *  card instead of wrapping the unit and making the whole row taller. */
function lineEms(value: string, unit: string) {
  let ems = 0;
  for (const char of value) ems += /[.,-]/.test(char) ? 0.4 : 0.68;
  return ems + (unit ? 0.3 + unit.length * 0.34 : 0);
}

const ReadingCard = memo(function ReadingCard({ card, hidden }: { card: Card; hidden: boolean }) {
  // A scalar with no data (see the backend) is shown as N/A, without a unit.
  const noData = card.unit.toLowerCase() === "no data";
  const value = noData ? "N/A" : (card.text ?? String(card.value));
  return (
    <div
      className={card.dimmed ? "card dimmed" : "card"}
      style={hidden ? { display: "none" } : undefined}
      onClick={event => { if (event.currentTarget.contains(event.target as Node)) toggleDimmed(card.name); }}
    >
      <h3>{card.name}</h3>
      <AddReading name={card.name}/>
      <div className="value" style={{ "--ems": lineEms(value, noData ? "" : card.unit) } as CSSProperties}>
        {value}{" "}
        <span className="unit">{noData ? "" : card.unit}</span>
      </div>
    </div>
  );
});
