import type { SheetActionCard } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { ActionCard } from "./ActionCard";

vi.mock("../api", () => ({ api: { rollSheetAction: vi.fn() } }));
vi.mock("../documents", () => ({ sheetChangeCount: () => 0, raiseZ: () => 1 }));

// Texts are in pt-BR, the app's default language.
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

const attackCard = (critical: boolean): SheetActionCard => ({
  document_id: "doc-1",
  sheet_name: "Ana",
  action_id: "sword",
  action_name: "Longsword",
  action_kind: "attack",
  attack: {
    natural: critical ? 20 : 12,
    bonus: 6,
    total: critical ? 26 : 18,
    critical,
    fumble: false,
  },
  damage: [],
  damage_pending: true,
  critical: false,
});

describe("ActionCard", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  beforeEach(() => {
    host = document.createElement("div");
  });
  afterEach(() => {
    dispose?.();
    vi.clearAllMocks();
  });

  const mount = async (card: SheetActionCard, mayRollDamage = true) => {
    dispose = render(
      () => (
        <ActionCard card={card} gameId="game-1" entryId="entry-1" mayRollDamage={mayRollDamage} />
      ),
      host,
    );
    await flush();
  };

  it("shows a critical hit and rolls its damage from the card", async () => {
    vi.mocked(api.rollSheetAction).mockResolvedValue(attackCard(true));
    await mount(attackCard(true));
    expect(host.querySelector(".action-card__total")?.textContent).toBe("26");
    expect(host.querySelector(".action-card__badge")?.textContent).toBe("Crítico!");
    const button = host.querySelector<HTMLButtonElement>("button");
    expect(button?.textContent).toBe("Rolar dano crítico");
    button?.click();
    await flush();
    await flush();
    expect(api.rollSheetAction).toHaveBeenCalledWith("game-1", "doc-1", "sword", {
      damage_for: "entry-1",
    });
    expect(host.querySelector("button")).toBeNull();
  });

  it("offers the damage button only to whoever may roll it", async () => {
    await mount(attackCard(false), false);
    expect(host.querySelector("button")).toBeNull();
  });

  it("shows each damage type and the save targets make", async () => {
    await mount({
      document_id: "doc-1",
      sheet_name: "Ana",
      action_id: "meteor",
      action_name: "Meteor Swarm",
      action_kind: "spell",
      slot_level: 9,
      damage: [
        { formula: "20d6", damage_type: "fire", dice: [{ sides: 6, values: [3, 4] }], total: 70 },
        { formula: "20d6", damage_type: "bludgeoning", dice: [], total: 65 },
      ],
      save: { ability: "dex", dc: 19, half_on_success: true, effect: "" },
      damage_pending: false,
      critical: false,
    });
    const types = [...host.querySelectorAll(".action-card__type")].map((t) => t.textContent);
    expect(types).toEqual(["Fogo", "Contundente"]);
    expect(host.textContent).toContain("Resistência de DES, CD 19");
    expect(host.textContent).toContain("metade do dano se passar");
    expect(host.textContent).toContain("espaço de nível 9");
    expect(host.querySelector("button")).toBeNull();
  });
});
