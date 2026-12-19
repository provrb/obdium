import { describe, expect, it, vi } from "vitest";

vi.mock("../tauri", () => ({ listen: () => {}, emit: () => {} }));
vi.mock("./connection", () => ({ connection: { get: () => ({}), subscribe: () => {} } }));
vi.mock("./ui", () => ({ ui: { get: () => ({}), subscribe: () => {} } }));
const { demandFor } = await import("./demand");

const nothing = { space: [], graphs: [], alerts: [], recording: null, maker: [], lists: 0 };

describe("demand", () => {
  it("asks for everything on Live data, and only for a Space's readings on a Space", () => {
    const open = { ...nothing, space: ["obd.01.0C"] };
    expect(demandFor("dashboard", false, [], open)).toEqual({ all: true, sources: [], skip: [], maker: [], record: false });
    expect(demandFor("space", false, [], open)).toEqual({ all: false, sources: ["obd.01.0C"], skip: [], maker: [], record: false });
    expect(demandFor("settings", false, [], open)).toEqual({ all: false, sources: [], skip: [], maker: [], record: false });
  });
  it("asks for a reading shared by a Space and a graph once", () => {
    expect(demandFor("space", false, [], { ...nothing, space: ["a", "b"], graphs: ["a"] }).sources).toEqual(["a", "b"]);
  });
  it("keeps asking for readings with an alert or in a recording, on any screen", () => {
    const open = { ...nothing, alerts: ["coolant"], recording: ["rpm"] };
    expect(demandFor("settings", false, [], open).sources).toEqual(["coolant", "rpm"]);
    expect(demandFor("dashboard", true, [], open)).toEqual({ all: false, sources: ["coolant", "rpm"], skip: [], maker: [], record: true });
  });
  it("records everything, whatever is open", () => {
    expect(demandFor("settings", true, [], { ...nothing, recording: [] }).record).toBe(true);
  });
  it("Pause stops Live data and graphs, not a Space", () => {
    expect(demandFor("dashboard", true, [], { ...nothing, graphs: ["a"] })).toEqual({ all: false, sources: [], skip: [], maker: [], record: false });
    expect(demandFor("space", true, [], { ...nothing, space: ["a"] }).sources).toEqual(["a"]);
  });
  it("skips a request only when every card it fills is stopped", () => {
    const cards = [
      { source: "o2", dimmed: true },
      { source: "o2", dimmed: false },
      { source: "rpm", dimmed: true },
    ];
    expect(demandFor("dashboard", false, cards, nothing).skip).toEqual(["rpm"]);
    expect(demandFor("graphs", false, cards, nothing).skip).toEqual([]);
  });
});
