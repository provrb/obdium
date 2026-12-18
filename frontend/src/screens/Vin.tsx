// VIN screen: decode a VIN into what it says about the car. The VIN is
// shown taken apart (which characters mean what), and the details are
// grouped by what they're about, each with a word on what it means.

import { useEffect, useState } from "react";
import { scrollFade } from "../lib/scrollFade";
import { createStore, useStore } from "../lib/store";
import { reportMatches, useSearchQuery } from "../state/ui";
import { chooseSavePath, emit, listen, writeText } from "../tauri";
import { Screen } from "./Screen";

interface Detail {
  key: string;
  value: string;
}

const vinDecoding = createStore({ vin: "", details: [] as Detail[], decoded: false, problem: "" });

/** What the backend sends for a detail it has no value for. */
const EMPTY = new Set(["", "N/A", "-1", "NOT APPLICABLE"]);

listen<Record<string, string>>("decode-vin-result", (result) => {
  const details: Detail[] = [];
  for (const [key, value] of Object.entries(result)) {
    if (key === "error_msg" || key === "vin" || EMPTY.has(String(value).trim().toUpperCase())) continue;
    details.push({ key, value: String(value).trim() });
  }
  const decoded = details.length > 0;
  const problem = result.error_msg || (decoded ? "" : "No details found for this VIN.");
  vinDecoding.set({ vin: result.vin ?? "", details, decoded, problem });
});

interface Field {
  label: string;
  /** What it means, for the ones whose name doesn't say. */
  about?: string;
  unit?: string;
  format?: (value: string) => string;
}

const FIELDS: Record<string, Field> = {
  make: { label: "Make" },
  model: { label: "Model" },
  model_year: { label: "Model year", about: "Can differ from the year it was built" },
  trim: { label: "Trim", about: "Which version of the model" },
  body_style: { label: "Body style" },
  drive_type: { label: "Drive", about: "Which wheels get the power" },
  steering_location: { label: "Steering side" },
  number_of_seats: { label: "Seats" },
  number_of_rows: { label: "Rows of seats" },
  gross_vehicle_weight_rating: { label: "Weight class", about: "The most it can weigh, fully loaded" },
  vehicle_base_price: { label: "Base price", about: "Brand new, before options", format: (value) => `$${Number(value).toLocaleString("en-US")}` },
  top_speed: { label: "Top speed", unit: "mph" },

  engine_model: { label: "Engine code", about: "Use it to find parts" },
  engine_displacement: { label: "Displacement", unit: "L", format: (value) => String(Number(Number(value).toFixed(1))) },
  cylinder_count: { label: "Cylinders" },
  fuel_type: { label: "Fuel" },
  fuel_delivery_type: { label: "Fuel delivery", about: "How fuel gets into the engine" },
  engine_manufacturer: { label: "Engine made by" },
  transmission_style: { label: "Transmission" },
  transmission_speeds: { label: "Gears" },

  brake_system: { label: "Brakes" },
  anti_lock_braking_system: { label: "Anti-lock brakes", about: "Keeps the wheels from locking up when you brake hard" },
  traction_control: { label: "Traction control", about: "Keeps the wheels from spinning when you take off" },
  dynamic_brake_support: { label: "Brake assist", about: "Brakes harder for you in an emergency stop" },
  front_wheel_size: { label: "Front wheels", unit: "in" },
  rear_wheel_size: { label: "Rear wheels", unit: "in" },
  axel_count: { label: "Axles" },

  airbag_locations_front: { label: "Front airbags" },
  airbag_locations_side: { label: "Side airbags" },
  airbag_locations_curtain: { label: "Curtain airbags", about: "Above the side windows" },
  airbag_locations_knee: { label: "Knee airbags" },
  backup_camera: { label: "Backup camera" },
  automatic_crash_notification: { label: "Crash alert", about: "Calls for help after a crash" },

  daytime_running_light: { label: "Daytime running lights" },
  semi_auto_headlamp_beam_switching: { label: "Auto high beam", about: "Dims for oncoming cars" },
  window_auto_reverse: { label: "Window auto reverse", about: "Rolls back down if something is in the way" },
  keyless_ignition: { label: "Keyless start" },

  vehicle_manufacturer: { label: "Built by" },
  plant_city: { label: "City" },
  plant_state: { label: "State" },
  plant_country: { label: "Country" },
};

const SECTIONS: { title: string; about: string; keys: string[] }[] = [
  {
    title: "Vehicle",
    about: "What it was sold as.",
    keys: ["make", "model", "model_year", "trim", "body_style", "drive_type", "steering_location", "number_of_seats", "number_of_rows", "gross_vehicle_weight_rating", "vehicle_base_price", "top_speed"],
  },
  {
    title: "Engine and transmission",
    about: "What it left the factory with. Parts differ by engine, so check this before you order.",
    keys: ["engine_model", "engine_displacement", "cylinder_count", "fuel_type", "fuel_delivery_type", "engine_manufacturer", "transmission_style", "transmission_speeds"],
  },
  {
    title: "Brakes and wheels",
    about: "What this model came with. The wheels on yours may have been replaced.",
    keys: ["brake_system", "anti_lock_braking_system", "traction_control", "dynamic_brake_support", "front_wheel_size", "rear_wheel_size", "axel_count"],
  },
  {
    title: "Safety",
    about: "What this model came with. Optional means only some cars have it. Check yours.",
    keys: ["airbag_locations_front", "airbag_locations_side", "airbag_locations_curtain", "airbag_locations_knee", "backup_camera", "automatic_crash_notification"],
  },
  {
    title: "Lights and comfort",
    about: "Other equipment this model came with.",
    keys: ["daytime_running_light", "semi_auto_headlamp_beam_switching", "window_auto_reverse", "keyless_ignition"],
  },
  {
    title: "Where it was built",
    about: "Character 11 of the VIN is the factory.",
    keys: ["vehicle_manufacturer", "plant_city", "plant_state", "plant_country"],
  },
];

/** The parts of a 17-character VIN and what each one says. */
const VIN_PARTS: { from: number; to: number; name: string; about: string }[] = [
  { from: 0, to: 3, name: "Maker", about: "Who built it and where" },
  { from: 3, to: 8, name: "Model", about: "Model, body, engine and safety equipment, in the maker's own code" },
  { from: 8, to: 9, name: "Check", about: "Catches typos. Required only in North America" },
  { from: 9, to: 10, name: "Year", about: "Model year" },
  { from: 10, to: 11, name: "Plant", about: "Which factory" },
  { from: 11, to: 17, name: "Serial", about: "The car's own number" },
];

/** The file keeps the format it always had: the backend's names, the VIN
 *  included, values in capitals. */
async function exportDetails(vin: string, details: Detail[]) {
  const vinObject: Record<string, string> = {};
  if (vin) vinObject.vin = vin;
  for (const detail of details) vinObject[detail.key] = detail.value.toUpperCase();

  const path = await chooseSavePath({
    title: "Save as JSON",
    defaultPath: "vin_details.json",
    filters: [{ name: "JSON", extensions: ["json"] }],
  });
  if (!path) return;

  await writeText(path, JSON.stringify(vinObject, null, 2));
}

const fieldFor = (key: string): Field => FIELDS[key] ?? { label: key.replaceAll("_", " ") };

function shown(detail: Detail) {
  const field = fieldFor(detail.key);
  return field.format ? field.format(detail.value) : detail.value;
}

/** Lets "Hatchback/Liftback/Notchback" break after a slash, not mid-word. */
const breakable = (text: string) => text.replaceAll("/", "/\u200b");

export function Vin() {
  const { vin: decodedVin, details, decoded, problem } = useStore(vinDecoding, (s) => s);
  const [vin, setVin] = useState("");
  const query = useSearchQuery("vin");

  const matchesQuery = (detail: Detail) => `${fieldFor(detail.key).label}${shown(detail)}`.toUpperCase().includes(query);
  const matches = details.filter(matchesQuery).length;
  useEffect(() => reportMatches("vin", matches), [matches, query]);

  const grouped = SECTIONS.map((section) => ({
    ...section,
    details: section.keys.flatMap((key) => details.filter((detail) => detail.key === key)),
  }));
  const placed = new Set(SECTIONS.flatMap((section) => section.keys));
  const rest = details.filter((detail) => !placed.has(detail.key));
  if (rest.length > 0) grouped.push({ title: "Other details", about: "", keys: [], details: rest });

  return (
    <Screen id="vin">
      <div id="vin-decoding-header" className="screen-label">
        VIN decoding
      </div>
      <div className="connection-details">Look up a car by its VIN</div>
      {/* The field first, then what to do with it, as in a search form. */}
      <form
        className="button-row vin-row"
        onSubmit={(event) => {
          event.preventDefault();
          const query = vin.trim();
          if (query !== "") emit("decode-vin", query);
        }}
      >
        <input
          className="vin-input"
          type="text"
          placeholder="Enter a VIN"
          aria-label="VIN"
          maxLength={17}
          spellCheck={false}
          autoComplete="off"
          value={vin}
          onChange={(e) => setVin(e.target.value.toUpperCase())}
        />
        <button id="vin-decode-start" type="submit" className="btn primary" disabled={vin.trim() === ""}>
          Decode
        </button>
        <button id="vin-export" type="button" disabled={!decoded} className="btn" onClick={() => exportDetails(decodedVin, details)}>
          Export
        </button>
      </form>
      {problem && (
        <p className="vin-problem" role="status">
          {problem}
        </p>
      )}

      <div className="vin-scroll fades" id="vin-container" ref={scrollFade}>
        {decodedVin.length === 17 && query === "" && (
          <div className="vin-parts" aria-label="What each part of the VIN means">
            {VIN_PARTS.map((part) => (
              <div key={part.name} className="vin-part">
                <b>{decodedVin.slice(part.from, part.to)}</b>
                <span className="vin-part-name">{part.name}</span>
                <span className="vin-part-about">{part.about}</span>
              </div>
            ))}
          </div>
        )}
        {grouped.map((section) => {
          const visible = section.details.filter(matchesQuery);
          if (visible.length === 0) return null;
          return (
            <section key={section.title} className="vin-section">
              <div className="agent-heading vin-section-title">{section.title}</div>
              {section.about && <p className="vin-section-about">{section.about}</p>}
              <div className="grid vin-grid">
                {visible.map((detail) => {
                  const field = fieldFor(detail.key);
                  return (
                    <div key={detail.key} className="card">
                      <h3>{field.label}</h3>
                      <div className={"value vin-value" + (shown(detail).length > 16 ? " long" : "")}>
                        {breakable(shown(detail))}
                        {field.unit && <span className="unit">{field.unit}</span>}
                      </div>
                      {field.about && <div className="vin-about">{field.about}</div>}
                    </div>
                  );
                })}
              </div>
            </section>
          );
        })}
      </div>
    </Screen>
  );
}
