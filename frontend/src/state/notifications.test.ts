import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../tauri", () => ({ listen: () => {}, emit: () => {}, invoke: async () => undefined }));
vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
vi.useFakeTimers();

const { closeNotice, endNotice, holdNotice, notifications, notify, releaseNotice } = await import("./notifications");
const { settings } = await import("./settings");

const texts = () => notifications.get().items.filter((n) => !n.removing).map((n) => n.text);
const only = (on: boolean) => settings.set(({ values }) => ({ values: { ...values, onlyProblems: on } }));
const done = (text: string) => notify({ key: text, kind: "done", text });
const problem = (text: string) => notify({ key: text, kind: "problem", text });

beforeEach(() => {
  only(false);
  notifications.get().items.forEach((n) => closeNotice(n.id));
  vi.runAllTimers();
});

describe("notices", () => {
  it("take finished jobs away, and keep problems", () => {
    done("saved");
    problem("failed");
    vi.advanceTimersByTime(6000);
    expect(texts()).toEqual(["failed"]);
  });

  it("wait while one is being read", () => {
    done("saved");
    const { id } = notifications.get().items[0];
    holdNotice(id);
    vi.advanceTimersByTime(60000);
    expect(texts()).toEqual(["saved"]);
    releaseNotice(id);
    vi.advanceTimersByTime(6000);
    expect(texts()).toEqual([]);
  });

  it("never drop a problem to make room", () => {
    done("saved");
    for (const text of ["a", "b", "c", "d"]) problem(text);
    done("saved again");
    expect(texts()).toEqual(["a", "b", "c", "d"]);
  });

  it("replace one about the same thing, with a fresh timer", () => {
    done("saved");
    vi.advanceTimersByTime(4000);
    done("saved");
    vi.advanceTimersByTime(4000);
    expect(texts()).toEqual(["saved"]);
    notify({ key: "saved", kind: "problem", text: "failed" });
    vi.advanceTimersByTime(60000);
    expect(texts()).toEqual(["failed"]);
  });

  it("stay until what they're about is over", () => {
    notify({ key: "car", kind: "ongoing", text: "car" });
    vi.advanceTimersByTime(60000);
    expect(texts()).toEqual(["car"]);
    endNotice("car");
    expect(texts()).toEqual([]);
  });

  it("only show problems when asked to", () => {
    done("saved");
    only(true);
    done("saved again");
    problem("failed");
    expect(texts()).toEqual(["failed"]);
  });
});
