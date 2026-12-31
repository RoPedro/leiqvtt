import { ApiRequestError, type Sheet } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { createSignal } from "solid-js";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { type SheetStore, useSheet } from "./sheetStore";

vi.mock("../api", () => ({
  api: { getSheet: vi.fn(), updateSheet: vi.fn(), rollFromSheet: vi.fn() },
}));
const live = vi.hoisted(() => ({ changes: (): number => 0 }));
vi.mock("../documents", () => ({ sheetChangeCount: () => live.changes() }));

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

const sheet = (level: number, version = level) =>
  ({ document_id: "doc-1", level, version }) as unknown as Sheet;

/** An answer that arrives when the test says so. */
function later() {
  let arrive: (sheet: Sheet) => void = () => {};
  const answer = new Promise<Sheet>((resolve) => {
    arrive = resolve;
  });
  return { answer, arrive };
}

describe("useSheet", () => {
  let dispose: (() => void) | undefined;
  afterEach(() => dispose?.());

  const mount = async () => {
    let store: SheetStore | undefined;
    const host = document.createElement("div");
    dispose = render(() => {
      store = useSheet("game-1", "doc-1");
      return null;
    }, host);
    await flush();
    if (!store) throw new Error("no store");
    return store;
  };

  it("loads the sheet, then shows the server's answer to each edit", async () => {
    vi.mocked(api.getSheet).mockResolvedValue(sheet(1));
    vi.mocked(api.updateSheet).mockResolvedValue(sheet(2));
    const store = await mount();
    expect(api.getSheet).toHaveBeenCalledWith("game-1", "doc-1");
    expect(store.sheet()?.level).toBe(1);
    await store.update({ level: 2 });
    await flush();
    expect(api.updateSheet).toHaveBeenCalledWith("game-1", "doc-1", { level: 2 });
    expect(store.sheet()?.level).toBe(2);
  });

  it("keeps the error code of a refused edit or roll", async () => {
    vi.mocked(api.getSheet).mockResolvedValue(sheet(1));
    vi.mocked(api.updateSheet).mockRejectedValue(
      new ApiRequestError(422, "sheet_value_invalid", "bad"),
    );
    vi.mocked(api.rollFromSheet).mockRejectedValue(new ApiRequestError(403, "forbidden", "no"));
    const store = await mount();
    await store.update({ level: 0 });
    await flush();
    expect(store.error()).toBe("sheet_value_invalid");
    expect(store.sheet()?.level).toBe(1);
    await store.roll({ type: "skill", data: "stealth" });
    await flush();
    expect(api.rollFromSheet).toHaveBeenCalledWith("game-1", "doc-1", {
      check: { type: "skill", data: "stealth" },
    });
    expect(store.error()).toBe("forbidden");
  });

  it("shows a save's answer even when the live update already asked for the sheet", async () => {
    const [changes, setChanges] = createSignal(0);
    live.changes = changes;
    const [save, reread] = [later(), later()];
    vi.mocked(api.getSheet).mockResolvedValueOnce(sheet(1)).mockReturnValueOnce(reread.answer);
    vi.mocked(api.updateSheet).mockReturnValueOnce(save.answer);
    const store = await mount();
    const saved = store.update({ level: 2 });
    setChanges(1); // the live frame beats the answer
    await flush();
    save.arrive(sheet(2));
    await saved;
    await flush();
    expect(store.sheet()?.level).toBe(2);
    reread.arrive(sheet(2));
  });

  it("never goes back to an older sheet when answers arrive out of order", async () => {
    const [changes, setChanges] = createSignal(0);
    live.changes = changes;
    const reread = later();
    vi.mocked(api.getSheet).mockResolvedValueOnce(sheet(1)).mockReturnValueOnce(reread.answer);
    vi.mocked(api.updateSheet).mockResolvedValueOnce(sheet(3));
    const store = await mount();
    setChanges(1); // reads the sheet as it was before the save below
    await flush();
    await store.update({ level: 3 });
    reread.arrive(sheet(2));
    await flush();
    expect(store.sheet()?.level).toBe(3);
  });
});
