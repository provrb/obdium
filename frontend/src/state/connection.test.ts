import { describe, expect, it, vi } from "vitest";

const { heard } = vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem() {}, removeItem() {} });
  vi.stubGlobal("requestAnimationFrame", () => 1);
  vi.stubGlobal("document", { addEventListener() {}, removeEventListener() {} });
  vi.stubGlobal("window", globalThis);
  return { heard: new Map<string, (payload: unknown) => void>() };
});
vi.mock("../tauri", () => ({
  listen: (name: string, run: (payload: unknown) => void) => {
    const before = heard.get(name);
    heard.set(name, before ? (payload) => (before(payload), run(payload)) : run);
  },
  emit: async () => {},
  invoke: async () => null,
  sleep: () => new Promise(() => {}),
  appWindow: () => ({ close() {} }),
}));
const { connection } = await import("./connection");
const { closeNotice, notifications } = await import("./notifications");

const status = (payload: object) =>
  heard.get("connection-status")!({ connected: true, serialPort: "COM3", baudRate: 38400, protocol: 0, message: "", ...payload });
const carNotice = () => notifications.get().items.find((n) => n.key === "car" && !n.removing);

describe("a car that isn't answering", () => {
  it("says what the adapter said, keeps it current, and goes when the car answers", async () => {
    status({ vehicleResponding: false, reason: null });
    await Promise.resolve();
    expect(connection.get().vehicleQuiet).toBe(true);
    expect(carNotice()?.why).toBe("Check that the ignition is on. Still trying.");

    const kLine = "Your adapter tried the older one-wire connection (K-line) and the car didn't answer.";
    status({ vehicleResponding: false, reason: kLine });
    expect(carNotice()?.why).toBe(`Check that the ignition is on. ${kLine} Still trying.`);

    // Closed, it stays closed while the car is still silent.
    closeNotice(carNotice()!.id);
    status({ vehicleResponding: false, reason: "Something else." });
    expect(carNotice()).toBeUndefined();

    status({ vehicleResponding: true, reason: null });
    expect(connection.get().vehicleQuiet).toBe(false);
    expect(carNotice()).toBeUndefined();
  });
});
