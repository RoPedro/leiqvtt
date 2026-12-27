import type { SheetAlignment } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { createSignal } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AlignmentPicker } from "./AlignmentPicker";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("alignment on the sheet", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
  });
  afterEach(() => {
    dispose?.();
    host.remove();
  });

  const mount = async (initial: SheetAlignment, canEdit = true) => {
    const [alignment, setAlignment] = createSignal(initial);
    const onPick = vi.fn((next: SheetAlignment) => {
      setAlignment(next);
    });
    dispose = render(
      () => <AlignmentPicker alignment={alignment()} canEdit={canEdit} onPick={onPick} />,
      host,
    );
    await flush();
    return onPick;
  };
  const opener = () => {
    const found = host.querySelector<HTMLButtonElement>(".alignment-picker__button");
    if (!found) throw new Error("no button");
    return found;
  };
  const cards = () => [...host.querySelectorAll<HTMLButtonElement>(".alignment-card")];
  const toggle = async () => {
    opener().click();
    await flush();
  };

  it("opens the nine as a grid, each with the colors of its two axes", async () => {
    const onPick = await mount("none");
    expect(opener().textContent).toBe("Nenhuma");
    expect(cards()).toHaveLength(0);
    await toggle();
    expect(cards().map((card) => card.textContent)).toEqual([
      "Caótico e Bom",
      "Neutro e Bom",
      "Leal e Bom",
      "Caótico e Neutro",
      "Neutro",
      "Leal e Neutro",
      "Caótico e Mau",
      "Neutro e Mau",
      "Leal e Mau",
    ]);
    expect(cards()[2]?.className).toContain("--x-lawful");
    expect(cards()[2]?.className).toContain("--y-good");
    expect(cards()[4]?.className).toContain("--x-neutral");
    expect(cards()[4]?.className).toContain("--y-neutral");

    cards()[2]?.click();
    await flush();
    expect(onPick).toHaveBeenCalledWith("lawful_good");
    expect(cards()).toHaveLength(0);
    expect(opener().textContent).toBe("Leal e Bom");
  });

  it("marks the current one, and can clear it", async () => {
    const onPick = await mount("neutral_evil");
    await toggle();
    const pressed = cards().filter((card) => card.getAttribute("aria-pressed") === "true");
    expect(pressed.map((card) => card.textContent)).toEqual(["Neutro e Mau"]);
    expect(document.activeElement).toBe(pressed[0]);
    // Picking it again changes nothing.
    pressed[0]?.click();
    await flush();
    expect(onPick).not.toHaveBeenCalled();

    await toggle();
    [...host.querySelectorAll("button")].find((b) => b.textContent === "Limpar tendência")?.click();
    await flush();
    expect(onPick).toHaveBeenCalledWith("none");
  });

  it("closes with Escape, or a press elsewhere", async () => {
    await mount("none");
    await toggle();
    cards()[0]?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(cards()).toHaveLength(0);
    expect(document.activeElement).toBe(opener());

    await toggle();
    cards()[0]?.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    await flush();
    expect(cards()).toHaveLength(9);
    document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    await flush();
    expect(cards()).toHaveLength(0);
  });

  const card = () => host.querySelector<HTMLElement>(".cursor-card");
  const point = async (
    element: Element | null | undefined,
    type: string,
    at: [number, number] = [0, 0],
  ) => {
    const [clientX, clientY] = at;
    element?.dispatchEvent(new PointerEvent(type, { clientX, clientY, pointerType: "mouse" }));
    await flush();
  };

  it("explains the alignment under the mouse on a card that follows it", async () => {
    await mount("none");
    const field = () => host.querySelector(".alignment-picker__field");
    await point(field(), "pointerenter");
    expect(card()).toBeNull();

    await toggle();
    await point(cards()[2], "pointerenter", [100, 50]);
    expect(card()?.textContent).toContain("Leal e Bom");
    expect(card()?.textContent).toContain("Um cavaleiro");
    const before = card()?.style.left;
    await point(cards()[2], "pointermove", [140, 50]);
    expect(Number.parseFloat(card()?.style.left ?? "")).toBe(Number.parseFloat(before ?? "") + 40);
    // On to the next one, then out of the grid.
    await point(cards()[2], "pointerleave");
    await point(cards()[8], "pointerenter", [200, 200]);
    expect(card()?.textContent).toContain("Leal e Mau");
    await point(cards()[8], "pointerleave");
    expect(card()).toBeNull();

    // Picking one leaves no card behind. (jsdom takes the focus going back to the button
    // for the keyboard's, which shows the button's own.)
    await point(cards()[2], "pointerenter", [100, 50]);
    cards()[2]?.click();
    await flush();
    opener().blur();
    await flush();
    expect(card()).toBeNull();

    // Now the button explains it, except while the grid is open.
    await point(field(), "pointerenter", [10, 10]);
    expect(card()?.textContent).toContain("Leal e Bom");
    await toggle();
    expect(card()?.closest(".alignment-picker__panel")).not.toBeNull();
    expect(host.querySelectorAll(".cursor-card")).toHaveLength(1);
  });

  it("explains it to viewers too", async () => {
    await mount("neutral", false);
    await point(host.querySelector(".alignment-picker__field"), "pointerenter", [10, 10]);
    expect(card()?.textContent).toContain("Um fazendeiro");
  });

  it("doesn't flash the card under a finger", async () => {
    await mount("neutral");
    const touch = new PointerEvent("pointerenter", { pointerType: "touch" });
    host.querySelector(".alignment-picker__field")?.dispatchEvent(touch);
    await flush();
    expect(card()).toBeNull();
  });

  it("doesn't open for viewers", async () => {
    await mount("chaotic_good", false);
    expect(opener().disabled).toBe(true);
    expect(opener().textContent).toBe("Caótico e Bom");
  });
});
