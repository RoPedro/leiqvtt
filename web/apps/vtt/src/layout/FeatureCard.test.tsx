import type { SheetFeatureText } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { afterEach, describe, expect, it } from "vitest";
import { FeatureCard } from "./FeatureCard";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

const shared = (text: string): SheetFeatureText => ({
  document_id: "doc-1",
  sheet_name: "Thorin",
  feature: {
    kind: "class_feature",
    key: "fury|tester|phb|1|phb",
    name: "Fury",
    origin: "Tester",
    level: 1,
    action: "bonus",
    status: "shown",
    added: false,
  },
  parts: [
    {
      kind: "class_feature",
      key: "fury|tester|phb|1|phb",
      name: "Fury",
      source: "PHB",
      source_name: "Player's Handbook",
      page: null,
      data: { entries: [text] },
    },
  ],
});

describe("FeatureCard", () => {
  let dispose: (() => void) | undefined;
  afterEach(() => dispose?.());

  const mount = async (text: string) => {
    const host = document.createElement("div");
    dispose = render(() => <FeatureCard shared={shared(text)} gameId="game-1" />, host);
    await flush();
    return host;
  };

  it("shows title, action type, origin, level and description", async () => {
    const host = await mount("You get angry.");
    for (const text of ["Fury", "Ação bônus", "Tester, nível 1", "Thorin", "You get angry."]) {
      expect(host.textContent).toContain(text);
    }
    expect(host.querySelector("button")).toBeNull();
  });

  it("folds a long description until asked", async () => {
    const host = await mount("Angry. ".repeat(100));
    const folded = () => host.querySelector(".feature-card__text--folded") !== null;
    expect(folded()).toBe(true);
    host.querySelector("button")?.click();
    await flush();
    expect(folded()).toBe(false);
    expect(host.querySelector("button")?.textContent).toBe("Mostrar menos");
  });
});
