// Hands this car's maker readings to Spaces, as readings like any other.

import { maker, type MakerReading } from "../../src/state/maker";
import { setMakerSources, type SourceInfo } from "./sources";

const SLOW = ["°C", "°F", "%"];
const RARE = ["km", "mi", "days", "months", "h"];

const toSource = (reading: MakerReading): SourceInfo => ({
  id: reading.id,
  name: reading.name,
  technical: reading.technical,
  kind: "number",
  unit: reading.unit,
  decimals: reading.decimals,
  range: reading.low !== null && reading.high !== null ? [reading.low, reading.high] : [0, 100],
  requires: "vehicle",
  provenance: "measured",
  // As backend/src/maker.rs paces them.
  interval: RARE.includes(reading.unit) ? 5000 : SLOW.includes(reading.unit) ? 2000 : 1000,
  legacy: reading.name,
  category: reading.system,
  states: reading.states ?? undefined,
});

function update() {
  const { car, answered, live } = maker.get();
  const offered = new Set([...(answered ?? []), ...live]);
  setMakerSources((car?.readings ?? []).map(toSource), offered);
}

let last = maker.get();
maker.subscribe(() => {
  const now = maker.get();
  if (now.car !== last.car || now.answered !== last.answered || now.live !== last.live) update();
  last = now;
});
update();
