// The agent tools offer the same readings as the Space picker. The backend
// gets them from backend/src/space/readings.json, which is made from the list
// here: `npx vitest run readings -u` rewrites it.

import { expect, test } from "vitest";
import { SOURCES } from "./sources";

test("the backend has the same readings", async () => {
  const readings = SOURCES.map((source) => ({
    id: source.id,
    name: source.name,
    technical: source.technical,
    kind: source.kind,
    unit: source.unit,
    category: source.category,
    needs: source.requires,
    derived: source.provenance === "derived",
    ...(source.kind === "number" && { low: source.range[0], high: source.range[1] }),
    ...(source.states && { states: source.states }),
  }));
  await expect(JSON.stringify(readings, null, 1) + "\n").toMatchFileSnapshot("../../../backend/src/space/readings.json");
});
