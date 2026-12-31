import type { SheetHitPoints } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { createSignal } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { HitPointsBox, TemporaryHitPointsBox } from "./HitPointsBox";
import type { SheetStore } from "./sheetStore";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("hit points boxes", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  const mount = async (canEdit = true, initial: Partial<SheetHitPoints> = {}) => {
    const [hitPoints, setHitPoints] = createSignal<SheetHitPoints>({
      current: 20,
      max: 45,
      temporary: 8,
      ...initial,
    });
    const update = vi.fn<SheetStore["update"]>(async () => true);
    const store = { update } as unknown as SheetStore;
    dispose = render(
      () => (
        <>
          <HitPointsBox store={store} hitPoints={hitPoints()} canEdit={canEdit} />
          <TemporaryHitPointsBox store={store} hitPoints={hitPoints()} canEdit={canEdit} />
        </>
      ),
      host,
    );
    await flush();
    return { update, setHitPoints };
  };

  const fields = () => {
    const [current, temporary] = host.querySelectorAll<HTMLInputElement>(".hit-points__field");
    if (!current || !temporary) throw new Error("expected two hit points fields");
    return { current, temporary };
  };
  const type = (field: HTMLInputElement, text: string) => {
    field.focus();
    field.value = text;
    field.dispatchEvent(new InputEvent("input", { bubbles: true }));
  };
  const pressEnter = async (field: HTMLInputElement) => {
    field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await flush();
  };

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
  });
  afterEach(() => {
    dispose?.();
    host.remove();
  });

  it("steps by one, and goes back to the maximum", async () => {
    const { update } = await mount();
    const steps = [...host.querySelectorAll<HTMLButtonElement>(".hit-points__step")];
    steps[0]?.click();
    expect(update).toHaveBeenLastCalledWith({ hit_points: { type: "adjust", data: -1 } });
    steps[1]?.click();
    expect(update).toHaveBeenLastCalledWith({ hit_points: { type: "adjust", data: 1 } });
    const maximum = host.querySelector<HTMLButtonElement>("legend button");
    expect(maximum?.textContent).toBe("Vida máxima: 45");
    maximum?.click();
    expect(update).toHaveBeenLastCalledWith({ hit_points: { type: "reset" } });
  });

  it("sends what was typed only on Enter, then shows the new value", async () => {
    const { update, setHitPoints } = await mount();
    const { current } = fields();
    type(current, "20+5");
    await flush();
    expect(update).not.toHaveBeenCalled();
    update.mockImplementationOnce(async () => {
      setHitPoints({ current: 25, max: 45, temporary: 8 });
      return true;
    });
    await pressEnter(current);
    expect(update).toHaveBeenCalledExactlyOnceWith({
      hit_points: { type: "enter", data: { text: "20+5", shown: 20 } },
    });
    expect(current.value).toBe("25");
  });

  it("puts the old value back when the field loses the focus", async () => {
    const { update } = await mount();
    const { current } = fields();
    type(current, "3");
    current.blur();
    await flush();
    expect(current.value).toBe("20");
    expect(update).not.toHaveBeenCalled();
  });

  it("keeps a refused entry, marked, until it is corrected or left", async () => {
    const { update } = await mount();
    const { temporary } = fields();
    update.mockResolvedValueOnce(false);
    type(temporary, "8+2");
    await pressEnter(temporary);
    expect(update).toHaveBeenCalledWith({ temporary_hit_points: { text: "8+2", shown: 8 } });
    expect(temporary.value).toBe("8+2");
    expect(temporary.getAttribute("aria-invalid")).toBe("true");
    temporary.blur();
    await flush();
    expect(temporary.value).toBe("8");
    expect(temporary.getAttribute("aria-invalid")).toBeNull();
  });

  it("keeps what is being typed when someone else changes the value", async () => {
    const { update, setHitPoints } = await mount();
    const { current } = fields();
    type(current, "20+5");
    setHitPoints({ current: 12, max: 45, temporary: 8 });
    await flush();
    expect(current.value).toBe("20+5");
    await pressEnter(current);
    // "20" is what the macro was typed around; the server applies +5 to the 12.
    expect(update).toHaveBeenCalledWith({
      hit_points: { type: "enter", data: { text: "20+5", shown: 20 } },
    });
  });

  it("only shows the numbers to someone who can't edit", async () => {
    await mount(false, { current: -3 });
    expect(host.querySelectorAll("button")).toHaveLength(0);
    expect(fields().current.disabled).toBe(true);
    expect(fields().current.value).toBe("-3");
    expect(host.querySelector("legend")?.textContent).toBe("Vida máxima: 45");
  });
});
