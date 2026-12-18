import { afterEach, expect, it, vi } from "vitest";
import type { LoadedSpace, SpaceDocument } from "../../src/spaces/types";
import { newDocument } from "../space/convert";
import { createMockSpaces } from "./spaces";

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it("round trips a Space as a new copy and only shares private notes on request", async () => {
  const invoke = createMockSpaces(0);
  const doc = newDocument("Battery", "amber", [
    { id: "note1", kind: "notes", x: 0, y: 0, w: 6, h: 2, bindings: [], text: "secret" },
  ]);
  const { id } = await invoke<SpaceDocument>("spaces_create", { doc });
  expect(await invoke("spaces_export_review", { id })).toMatchObject({ privateNotes: ["note1"] });

  let file: Blob;
  vi.spyOn(URL, "createObjectURL").mockImplementation(blob => {
    file = blob as Blob;
    return "blob:test";
  });
  vi.stubGlobal("document", {
    createElement: (tag: string) => tag === "a" ? { click() {} } : {
      files: [file],
      onchange: () => {},
      click() { this.onchange() },
    },
  });

  for (const includePrivateNotes of [false, true]) {
    await invoke("spaces_export", { id, includePrivateNotes });
    expect((await file!.text()).includes("secret")).toBe(includePrivateNotes);
    const imported = await invoke<LoadedSpace>("spaces_import");
    expect(imported.doc.id).not.toBe(id);
    expect(imported.doc.layout).toEqual(doc.layout);
    expect(imported.doc.widgets.note1.config?.text).toBe(includePrivateNotes ? "secret" : "");
  }
});
