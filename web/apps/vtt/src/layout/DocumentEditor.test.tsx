import { ApiRequestError, type Document } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { m } from "../paraglide/messages.js";
import { DocumentEditor } from "./DocumentWindow";

vi.mock("../api", () => ({
  api: {
    uploadAsset: vi.fn(),
    updateDocument: vi.fn(),
    assetBlob: vi.fn(),
    assets: vi.fn(),
    assetThumbnail: vi.fn(),
  },
}));

const saved: Document = {
  id: "doc-1",
  campaign_id: "game-1",
  title: "asdf",
  sheet: null,
  image_asset_id: null,
  owner_id: null,
  owner_name: null,
  visibility: { type: "hidden" },
  archived: false,
  version: 1,
  updated_at: "2026-12-19T00:00:00.000Z",
  description: "",
  gm_notes: "",
  actor_id: null,
  created_at: "2026-12-19T00:00:00.000Z",
};

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

function type(field: HTMLInputElement | HTMLTextAreaElement, text: string): void {
  field.value = text;
  field.dispatchEvent(new Event("input", { bubbles: true }));
}

describe("DocumentEditor", () => {
  let host: HTMLDivElement;
  let dispose: () => void;
  let done: ReturnType<typeof vi.fn<(saved: Document | undefined) => void>>;

  beforeEach(() => {
    vi.mocked(api.uploadAsset).mockResolvedValue({
      id: "asset-1",
      campaign_id: "game-1",
      name: "token.webp",
      width: 10,
      height: 10,
      content_type: "image/webp",
      size_bytes: 10,
      created_at: "2026-12-19T00:00:00.000Z",
    });
    vi.mocked(api.updateDocument).mockImplementation(async () => ({
      ...saved,
      version: 2,
    }));
    vi.mocked(api.assetBlob).mockRejectedValue(new Error("no images in tests"));
    done = vi.fn<(saved: Document | undefined) => void>();
    host = document.createElement("div");
    document.body.append(host);
    dispose = render(
      () => (
        <DocumentEditor
          document={saved}
          gameId="game-1"
          isGm={true}
          canDelete={false}
          onDelete={() => undefined}
          onDone={done}
          onReload={() => undefined}
        />
      ),
      host,
    );
  });

  afterEach(() => {
    dispose();
    host.remove();
    vi.clearAllMocks();
  });

  const field = <T extends Element>(selector: string) => {
    const element = host.querySelector<T>(selector);
    if (!element) throw new Error(`missing ${selector}`);
    return element;
  };

  // Regression: uploading an image re-applied the saved texts to the fields, wiping what
  // had been typed (Solid re-ran the fields' `value` bindings with the busy flag).
  it("keeps typed text when an image is uploaded before saving", async () => {
    const description = "# um\n\n## Dois\n\n*it*, **neg**, ~test~, _test_";
    type(field<HTMLInputElement>('input[name="title"]'), "Carta");
    type(field<HTMLTextAreaElement>('textarea[name="description"]'), description);
    type(field<HTMLTextAreaElement>('textarea[name="gm_notes"]'), "asdf");

    const file = field<HTMLInputElement>('input[type="file"]');
    Object.defineProperty(file, "files", {
      configurable: true,
      value: [new File(["webp"], "token.webp", { type: "image/webp" })],
    });
    file.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    // The server lets players upload only for a document of theirs.
    expect(api.uploadAsset).toHaveBeenCalledWith(
      "game-1",
      expect.any(File),
      expect.objectContaining({ documentId: "doc-1" }),
    );

    // The fields still hold what was typed…
    expect(field<HTMLInputElement>('input[name="title"]').value).toBe("Carta");
    expect(field<HTMLTextAreaElement>('textarea[name="description"]').value).toBe(description);

    // …and Save sends all of it.
    field<HTMLFormElement>("form").requestSubmit();
    await flush();
    expect(api.updateDocument).toHaveBeenCalledWith("game-1", "doc-1", {
      version: 1,
      title: "Carta",
      description,
      gm_notes: "asdf",
      image_asset_id: "asset-1",
    });
    expect(done).toHaveBeenCalledOnce();
  });

  const pickImage = async (size: number) => {
    const file = field<HTMLInputElement>('input[type="file"]');
    const image = new File(["png"], "big.png", { type: "image/png" });
    Object.defineProperty(image, "size", { value: size });
    Object.defineProperty(file, "files", { configurable: true, value: [image] });
    file.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
  };
  // Upload problems open a dialog.
  const alertText = () => document.querySelector('dialog [role="alert"]')?.textContent ?? "";
  const dismiss = async () => {
    document.querySelector<HTMLFormElement>("dialog form")?.requestSubmit();
    await flush();
  };
  const saveButton = () => field<HTMLButtonElement>('button[type="submit"]');
  const fileInput = () => field<HTMLInputElement>('input[type="file"]');

  // Regression: an image over 10 MB left Save and "choose image" locked, with no message.
  it("refuses an image over 10 MB with a message, and nothing stays locked", async () => {
    type(field<HTMLTextAreaElement>('textarea[name="description"]'), "Texto novo");
    await pickImage(22_673_085);
    expect(api.uploadAsset).not.toHaveBeenCalled();
    expect(alertText()).toContain("10 MB");
    expect(saveButton().disabled).toBe(false);
    expect(fileInput().disabled).toBe(false);
    await dismiss();
    expect(document.querySelector("dialog")).toBeNull();

    field<HTMLFormElement>("form").requestSubmit();
    await flush();
    expect(api.updateDocument).toHaveBeenCalledWith("game-1", "doc-1", {
      version: 1,
      description: "Texto novo",
    });
  });

  it("says the image is too large when a proxy turns the server's 413 into a bare error", async () => {
    vi.mocked(api.uploadAsset).mockRejectedValue(
      new ApiRequestError(413, "http_error", "HTTP 413"),
    );
    await pickImage(1_000);
    expect(alertText()).toContain("10 MB");
    expect(fileInput().disabled).toBe(false);
  });

  it("keeps Save available while an upload is still running", async () => {
    vi.mocked(api.uploadAsset).mockReturnValue(new Promise(() => undefined)); // never answers
    type(field<HTMLTextAreaElement>('textarea[name="description"]'), "Enquanto envia");
    await pickImage(1_000);
    expect(fileInput().disabled).toBe(true); // one upload at a time
    expect(saveButton().disabled).toBe(false);
    field<HTMLFormElement>("form").requestSubmit();
    await flush();
    expect(api.updateDocument).toHaveBeenCalledWith("game-1", "doc-1", {
      version: 1,
      description: "Enquanto envia",
    });
  });

  it("uses an image from the game's Assets without uploading it again", async () => {
    vi.mocked(api.assetThumbnail).mockRejectedValue(new Error("no images in tests"));
    vi.mocked(api.assets).mockResolvedValue({
      assets: [
        {
          id: "map-1",
          campaign_id: "game-1",
          name: "Vila.png",
          content_type: "image/png",
          size_bytes: 10,
          width: 10,
          height: 10,
          created_at: "2026-12-26T00:00:00.000Z",
        },
      ],
    });
    field(".new-doc").dispatchEvent(new MouseEvent("mouseenter"));
    await flush();
    const option = [...host.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (item) => item.textContent === m.document_image_from_assets(),
    );
    option?.click();
    await flush();
    await flush();
    document.querySelector<HTMLButtonElement>("dialog .asset-card--choice")?.click();
    await flush();
    expect(document.querySelector("dialog")).toBeNull();
    field<HTMLFormElement>("form").requestSubmit();
    await flush();
    expect(api.uploadAsset).not.toHaveBeenCalled();
    expect(api.updateDocument).toHaveBeenCalledWith("game-1", "doc-1", {
      version: 1,
      image_asset_id: "map-1",
    });
  });

  it("sends only what changed", async () => {
    type(field<HTMLTextAreaElement>('textarea[name="description"]'), "Nova descrição");
    field<HTMLFormElement>("form").requestSubmit();
    await flush();
    expect(api.updateDocument).toHaveBeenCalledWith("game-1", "doc-1", {
      version: 1,
      description: "Nova descrição",
    });
  });
});
