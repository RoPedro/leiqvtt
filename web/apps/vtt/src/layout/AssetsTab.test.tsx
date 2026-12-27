import { ApiRequestError, type Asset } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { m } from "../paraglide/messages.js";
import { AssetsTab } from "./AssetsTab";

vi.mock("../api", () => ({
  api: { assets: vi.fn(), uploadAsset: vi.fn(), deleteAsset: vi.fn(), assetThumbnail: vi.fn() },
}));

const asset = (id: string, name: string): Asset => ({
  id,
  campaign_id: "game-1",
  name,
  content_type: "image/png",
  size_bytes: 2_500_000,
  width: 4096,
  height: 2048,
  created_at: "2026-12-26T00:00:00.000Z",
});

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("AssetsTab", () => {
  let host: HTMLDivElement;
  let dispose: () => void;

  beforeEach(async () => {
    vi.mocked(api.assets).mockResolvedValue({ assets: [asset("a", "Vila.png")] });
    vi.mocked(api.assetThumbnail).mockRejectedValue(new Error("no images in tests"));
    host = document.createElement("div");
    document.body.append(host);
    dispose = render(() => <AssetsTab gameId="game-1" />, host);
    await flush();
  });

  afterEach(() => {
    dispose();
    host.remove();
    vi.clearAllMocks();
  });

  const names = () => [...host.querySelectorAll(".asset-card__name")].map((n) => n.textContent);
  const alertText = () => host.querySelector('[role="alert"]')?.textContent ?? "";
  const pick = async (...files: File[]) => {
    const input = host.querySelector<HTMLInputElement>('input[type="file"]');
    if (!input) throw new Error("no file input");
    Object.defineProperty(input, "files", { configurable: true, value: files });
    input.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    await flush();
  };

  it("adds what was uploaded, and says which files were refused and why", async () => {
    const huge = new File(["x"], "enorme.png");
    Object.defineProperty(huge, "size", { value: 50_000_001 });
    vi.mocked(api.uploadAsset)
      .mockResolvedValueOnce(asset("b", "Taverna.png"))
      .mockRejectedValueOnce(new ApiRequestError(422, "asset_dimensions_too_large", "too wide"));
    await pick(new File(["x"], "Taverna.png"), huge, new File(["x"], "larga.png"));

    expect(api.uploadAsset).toHaveBeenCalledTimes(2); // the huge one isn't sent
    expect(names()).toEqual(["Taverna.png", "Vila.png"]);
    expect(alertText()).toContain("enorme.png: ");
    expect(alertText()).toContain("50 MB");
    expect(alertText()).toContain("larga.png: ");
    expect(alertText()).toContain("8.192");
    expect(host.querySelector<HTMLInputElement>('input[type="file"]')?.disabled).toBe(false);
  });

  it("deletes only after confirming, and keeps an image that is in use", async () => {
    const confirm = async () => {
      document.querySelector<HTMLFormElement>("dialog form")?.requestSubmit();
      await flush();
    };
    host.querySelector<HTMLButtonElement>(".asset-card__delete")?.click();
    await flush();
    expect(api.deleteAsset).not.toHaveBeenCalled();
    vi.mocked(api.deleteAsset).mockRejectedValueOnce(
      new ApiRequestError(409, "asset_in_use", "in use"),
    );
    await confirm();
    expect(document.querySelector("dialog")?.textContent).toContain(m.assets_error_in_use());
    expect(names()).toEqual(["Vila.png"]);
    vi.mocked(api.deleteAsset).mockResolvedValueOnce(undefined);
    await confirm();
    expect(names()).toEqual([]);
  });
});
