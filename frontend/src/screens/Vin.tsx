import { useEffect, useState } from "react";
import { createStore, useStore } from "../lib/store";
import { addNotification } from "../state/notifications";
import { reportMatches, useSearchQuery } from "../state/ui";
import { chooseSavePath, emit, listen, writeText } from "../tauri";
import { Screen } from "./Screen";

interface Detail {
  name: string;
  value: string;
}

const vinDecoding = createStore({ details: [] as Detail[], decoded: false });

// Show the vehicle's details, except fields it has no value for.
listen<Record<string, string>>("decode-vin-result", (result) => {
  addNotification("VIN DECODING", result.error_msg);

  const details: Detail[] = [];
  for (const [key, value] of Object.entries(result)) {
    if (key === "error_msg" || value == "N/A" || value == "-1") continue;
    details.push({ name: key.replaceAll("_", " ").toUpperCase(), value: String(value).toUpperCase() });
  }
  vinDecoding.set({ details, decoded: true });
});

const quietButton = { backgroundColor: "#1f1f1f", width: 140, marginTop: -5 };

async function exportDetails(details: Detail[]) {
  const vinObject: Record<string, string> = {};
  for (const detail of details) {
    vinObject[detail.name.replaceAll(" ", "_").toLowerCase()] = detail.value.trim();
  }

  const path = await chooseSavePath({
    title: "Save as JSON",
    defaultPath: "vin_details.json",
    filters: [{ name: "JSON", extensions: ["json"] }],
  });
  if (!path) return;

  await writeText(path, JSON.stringify(vinObject, null, 2));
}

export function Vin() {
  const { details, decoded } = useStore(vinDecoding, (s) => s);
  const [vin, setVin] = useState("");
  const query = useSearchQuery("vin");

  const matchesQuery = (detail: Detail) => `${detail.name}${detail.value}`.toUpperCase().includes(query);
  const matches = details.filter(matchesQuery).length;
  useEffect(() => reportMatches("vin", matches), [matches, query]);

  return (
    <Screen id="vin">
      <div id="vin-decoding-header" className="screen-label">
        VIN DECODING
      </div>
      <div className="connection-details">INPUT VIN TO RETRIEVE SPECIFIC VEHICLE DETAILS</div>
      <div className="button-row" style={{ marginBottom: 20 }}>
        <button id="vin-export" disabled={!decoded} className="btn" style={quietButton} onClick={() => exportDetails(details)}>
          Export
        </button>
        <button
          id="vin-decode-start"
          className="btn primary"
          style={quietButton}
          onClick={() => {
            const query = vin.trim();
            if (query !== "") emit("decode-vin", query);
          }}
        >
          Decode
        </button>
        <input className="vin-input" type="text" placeholder="Enter VIN" value={vin} onChange={(e) => setVin(e.target.value)} />
      </div>
      <div className="grid" id="vin-container">
        {details.map((detail) => (
          <div key={detail.name} className="card" style={matchesQuery(detail) ? undefined : { display: "none" }}>
            <h3>{detail.name}</h3>
            <div
              className="value"
              style={{ fontSize: "1.3rem", wordBreak: "break-word", whiteSpace: "normal", maxWidth: 320 }}
            >
              {detail.value}
            </div>
          </div>
        ))}
      </div>
    </Screen>
  );
}
