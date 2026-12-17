import { memo, useEffect } from "react";
import { useStore } from "../lib/store";
import { clearCards, dashboard, toggleDimmed, togglePaused, type Card } from "../state/readings";
import { reportMatches, useSearchQuery } from "../state/ui";
import { Screen } from "./Screen";

const quietButton = { backgroundColor: "#1f1f1f", width: 105, marginTop: -5 };

export function Dashboard() {
  const cards = useStore(dashboard, (s) => s.cards);
  const paused = useStore(dashboard, (s) => s.paused);
  const query = useSearchQuery("dashboard");

  const matches = cards.filter((card) => card.name.toUpperCase().includes(query)).length;
  useEffect(() => reportMatches("dashboard", matches), [matches, query]);

  return (
    <Screen id="dashboard">
      <div id="dashboard-header" className="screen-label">
        OBD OVERVIEW
      </div>
      <div className="connection-details">MONITOR REAL-TIME VEHICLE OBD VALUES</div>
      <div className="button-row" style={{ marginBottom: 20 }}>
        <div className="btn" id="obd-pause" style={quietButton} onClick={togglePaused}>
          {paused ? "RESUME" : "PAUSE"}
        </div>
        <div className="btn" id="obd-clear" style={quietButton} onClick={clearCards}>
          CLEAR
        </div>
      </div>

      <div className="grid" id="dashboard-cards" style={{ display: "grid" }}>
        {cards.map((card) => (
          <ReadingCard key={card.name} card={card} hidden={!card.name.toUpperCase().includes(query)} />
        ))}
      </div>
    </Screen>
  );
}

const ReadingCard = memo(function ReadingCard({ card, hidden }: { card: Card; hidden: boolean }) {
  // A scalar with no data (see the backend) is shown as N/A, without a unit.
  const noData = card.unit.toLowerCase() === "no data";
  return (
    <div
      className={card.dimmed ? "card dimmed" : "card"}
      style={hidden ? { display: "none" } : undefined}
      onClick={() => toggleDimmed(card.name)}
    >
      <h3>{card.name}</h3>
      <div className="value">
        {noData ? "N/A" : String(card.value)}{" "}
        <span className="unit">{noData ? "" : card.unit}</span>
      </div>
    </div>
  );
});
