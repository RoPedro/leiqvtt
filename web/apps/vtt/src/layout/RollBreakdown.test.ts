import type { RollResult } from "@leiqvtt/client-sdk";
import { describe, expect, it } from "vitest";
import { m } from "../paraglide/messages.js";
import { rolledText } from "./RollBreakdown";

const roll = (extra: Partial<RollResult>): RollResult => ({
  id: "r",
  count: 1,
  sides: 20,
  modifier: 6,
  visibility: "public",
  dice: [14],
  total: 20,
  ...extra,
});

describe("rolledText", () => {
  it("names the check and the sheet for sheet rolls", () => {
    const text = rolledText(
      "ana",
      roll({
        label: {
          document_id: "d",
          sheet_name: "Thorin",
          check: { type: "skill", data: "athletics" },
        },
      }),
    );
    expect(text).toBe(
      m.chat_rolled_check({ name: "ana", check: m.sheet_skill_athletics(), sheet: "Thorin" }),
    );
    const save = rolledText(
      "ana",
      roll({
        label: { document_id: "d", sheet_name: "Thorin", check: { type: "save", data: "wis" } },
      }),
    );
    expect(save).toContain(m.sheet_ability_wis());
  });

  it("shows the dice for other rolls", () => {
    expect(rolledText("ana", roll({ count: 3, sides: 6, modifier: 0 }))).toBe(
      m.chat_rolled({ name: "ana", formula: "3d6" }),
    );
  });
});
