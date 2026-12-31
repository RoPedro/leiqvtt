import { render } from "@solidjs/web";
import { createSignal } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DeathSavesBox } from "./DeathSavesBox";
import type { SheetStore } from "./sheetStore";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("DeathSavesBox", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  const mount = async (canEdit = true) => {
    const [saves, setSaves] = createSignal({ successes: 1, failures: 2 });
    const store = { update: vi.fn(async () => true), roll: vi.fn(async () => {}) };
    dispose = render(
      () => (
        <DeathSavesBox store={store as unknown as SheetStore} saves={saves()} canEdit={canEdit} />
      ),
      host,
    );
    await flush();
    return { ...store, setSaves };
  };
  const circles = () => [...host.querySelectorAll<HTMLInputElement>("input")];
  const filled = () => circles().map((circle) => circle.checked);
  const label = () => host.querySelector<HTMLButtonElement>("button");

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
  });
  afterEach(() => {
    dispose?.();
    host.remove();
  });

  it("fills a circle for each success and failure", async () => {
    const { setSaves } = await mount();
    expect(filled()).toEqual([true, false, false, true, true, false]);
    setSaves({ successes: 3, failures: 0 });
    await flush();
    expect(filled()).toEqual([true, true, true, false, false, false]);
  });

  it("rolls when the label is clicked", async () => {
    const { roll } = await mount();
    expect(label()?.textContent).toBe("Salvaguarda contra a morte");
    label()?.click();
    expect(roll).toHaveBeenCalledExactlyOnceWith({ type: "death_save" });
  });

  it("sets a count by hand", async () => {
    const { update } = await mount();
    circles()[2]?.click();
    expect(update).toHaveBeenLastCalledWith({ death_saves: { successes: 3 } });
    circles()[3]?.click();
    expect(update).toHaveBeenLastCalledWith({ death_saves: { failures: 0 } });
  });

  it("is read-only for someone who can't edit", async () => {
    await mount(false);
    expect(circles().every((circle) => circle.disabled)).toBe(true);
    expect(label()?.disabled).toBe(true);
  });
});
