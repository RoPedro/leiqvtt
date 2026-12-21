import type { SheetAbility } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { describe, expect, it } from "vitest";
import { AbilityIcon } from "./AbilityIcon";

// The icons aren't on the sheet right now; this keeps them working for later.
describe("AbilityIcon", () => {
  it("draws a decorative icon for each ability", () => {
    const abilities: SheetAbility[] = ["str", "dex", "con", "int", "wis", "cha"];
    for (const ability of abilities) {
      const host = document.createElement("div");
      const dispose = render(() => <AbilityIcon ability={ability} />, host);
      const icon = host.querySelector(`.ability-icon--${ability} svg`);
      expect(icon?.getAttribute("aria-hidden"), ability).toBe("true");
      expect(icon?.querySelectorAll("path, circle").length, ability).toBeGreaterThan(0);
      dispose();
    }
  });
});
