import {
  ApiRequestError,
  type Asset,
  type SceneImage,
  type SceneImages,
  type ServerFrame,
} from "@leiqvtt/client-sdk";
import { createTabletop } from "@leiqvtt/tabletop";
import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { onLibraryUpload } from "../images";
import { subscribeGame } from "../live";
import { dragToMap } from "../mapDrag";
import { m } from "../paraglide/messages.js";
import { useGameScenes } from "../scenes";
import type { Role } from "../session";
import { ImageMenu } from "./ImageMenu";
import { SceneCanvas, SceneNotice } from "./SceneStage";

vi.mock("../api", () => ({
  api: {
    placeSceneImage: vi.fn(async () => ({})),
    updateSceneImages: vi.fn(),
    deleteSceneImages: vi.fn(async () => {}),
    undoSceneEdit: vi.fn(async () => {}),
    uploadAsset: vi.fn(),
  },
}));
// jsdom has no WebGL: a stand-in for the renderer. The map's origin is the page's.
const table = vi.hoisted(() => ({
  resize: vi.fn(),
  setScene: vi.fn(),
  setTool: vi.fn(),
  setEditable: vi.fn(),
  worldAt: vi.fn((x: number, y: number) => ({ x: x / 70, y: y / 70 })),
  dispose: vi.fn(),
}));
vi.mock("@leiqvtt/tabletop", () => ({ createTabletop: vi.fn(async () => table) }));
vi.mock("@leiqvtt/geometry-wasm", () => ({ loadGeometry: vi.fn(async () => {}) }));
vi.mock("../live", () => ({ subscribeGame: vi.fn(() => () => {}) }));

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
const at = (x: number) => ({ x, y: 0, width: 2, height: 2 });
const MAP: SceneImage = {
  id: "i1",
  asset_id: "a1",
  layer: "map",
  z: 0,
  rect: at(0),
  locked: false,
};
const SCENE = {
  id: "s1",
  campaign_id: "game-1",
  name: "Vila",
  public: false,
  grid: { color: "#ffffff", opacity: 10 },
};

function Game(props: { role: Role }) {
  useGameScenes("game-1");
  return (
    <>
      <SceneCanvas role={props.role} gameId="game-1" />
      <SceneNotice role={props.role} gameId="game-1" />
      <ImageMenu gameId="game-1" />
    </>
  );
}

/** What jsdom lacks: a drag with data. */
function drag(
  type: string,
  files: File[] = [],
  more: { altKey?: boolean; shiftKey?: boolean } = {},
): DragEvent {
  const data = new Map<string, string>();
  const event = new MouseEvent(type, {
    bubbles: true,
    cancelable: true,
    clientX: 140,
    clientY: 70,
    ...more,
  });
  Object.defineProperty(event, "dataTransfer", {
    value: {
      files,
      get types() {
        return [...data.keys(), ...(files.length > 0 ? ["Files"] : [])];
      },
      setData: (key: string, value: string) => data.set(key, value),
      getData: (key: string) => data.get(key) ?? "",
    },
  });
  return event as DragEvent;
}

describe("images on the map", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
    HTMLDialogElement.prototype.showModal = function () {
      this.open = true;
    };
  });
  afterEach(() => {
    dispose?.();
    host.remove();
    vi.clearAllMocks();
  });

  const push = async (frame: ServerFrame) => {
    vi.mocked(subscribeGame).mock.lastCall?.[1](frame);
    await flush();
  };
  const show = async (role: Role) => {
    dispose = render(() => <Game role={role} />, host);
    await flush();
    await push({
      type: "welcome",
      data: {
        user: { id: "u", username: "u", display_name: "U", role: "admin", campaign_id: "game-1" },
        scenes: { scenes: [SCENE], current_scene_id: "s1", home_scene_id: "s1", gm: null },
        scene: { scene: SCENE, seq: 1, read_only: false, images: [MAP], undo: null },
      },
    });
    await vi.waitFor(() => expect(table.setScene).toHaveBeenCalled());
    await flush();
  };
  const renderer = () => {
    const options = vi.mocked(createTabletop).mock.lastCall?.[1];
    if (!options) throw new Error("no renderer");
    return options;
  };
  const select = async (...ids: string[]) => {
    renderer().onSelect?.(ids);
    await flush();
  };
  const imageEvent = (image: SceneImage, seq: number): ServerFrame => ({
    type: "scene_event",
    data: { scene_id: "s1", seq, event: { type: "images_changed", data: { images: [image] } } },
  });
  /** Where the renderer was last told the images are. */
  const xs = () =>
    table.setScene.mock.lastCall?.[0].images.map((image: SceneImage) => image.rect.x);
  /** By its label, without the shortcut some show. */
  const button = (label: string) =>
    [...host.querySelectorAll("button")].find((each) => each.firstChild?.textContent === label);
  const click = async (label: string) => {
    const found = button(label);
    if (!found) throw new Error(`no button ${label}`);
    found.click();
    await flush();
  };
  const notice = () => host.querySelector(".stage__notices")?.textContent ?? "";
  const drop = async (event: DragEvent) => {
    host.querySelector("canvas")?.dispatchEvent(event);
    await flush();
  };

  it("gives the renderer the images and follows their changes", async () => {
    await show("gm");
    expect(table.setEditable).toHaveBeenLastCalledWith(true);
    expect(table.setScene).toHaveBeenLastCalledWith({
      id: "s1",
      grid: SCENE.grid,
      images: [{ id: "i1", assetId: "a1", layer: "map", z: 0, rect: at(0), locked: false }],
    });
    await push(imageEvent({ ...MAP, id: "i2", rect: at(9) }, 2));
    expect(xs()).toEqual([0, 9]);
    await push({
      type: "scene_event",
      data: {
        scene_id: "s1",
        seq: 3,
        event: { type: "images_removed", data: { image_ids: ["i1"] } },
      },
    });
    expect(xs()).toEqual([9]);
  });

  it("keeps a moved image in place until the last answer", async () => {
    await show("gm");
    const answers: ((reply: SceneImages) => void)[] = [];
    vi.mocked(api.updateSceneImages).mockImplementation(
      () => new Promise((resolve) => answers.push(resolve)),
    );
    renderer().onMoveImages?.([{ id: "i1", rect: at(3) }]);
    await flush();
    renderer().onMoveImages?.([{ id: "i1", rect: at(5) }]);
    await flush();
    expect(xs()).toEqual([5]);
    // The first move arrives when the second is already on its way: no jumping back.
    await push(imageEvent({ ...MAP, rect: at(3) }, 2));
    answers[0]?.({ images: [{ ...MAP, rect: at(3) }] });
    await flush();
    expect(xs()).toEqual([5]);
    answers[1]?.({ images: [{ ...MAP, rect: at(5) }] });
    await flush();
    // Afterwards the server decides again.
    await push(imageEvent({ ...MAP, rect: at(8) }, 4));
    expect(xs()).toEqual([8]);
  });

  it("puts an image back when the server refuses the move", async () => {
    await show("gm");
    vi.mocked(api.updateSceneImages).mockRejectedValueOnce(
      new ApiRequestError(409, "scene_image_locked", ""),
    );
    renderer().onMoveImages?.([{ id: "i1", rect: at(3) }]);
    await flush();
    await flush();
    expect(xs()).toEqual([0]);
    expect(notice()).toContain(m.map_error_locked());
  });

  const press = async (target: Element | null | undefined, init: KeyboardEventInit) => {
    target?.dispatchEvent(
      new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init }),
    );
    await flush();
  };
  const menu = () => host.querySelector(".image-menu");
  /** What the renderer reports for a right click on an image. */
  const openMenu = async () => {
    renderer().onMenu?.({ x: 10, y: 20 });
    await flush();
  };
  const changes = () => vi.mocked(api.updateSceneImages).mock.lastCall?.[2].changes;

  it("offers what can be done with the selected images, together", async () => {
    await show("gm");
    expect(host.querySelector(".image-menu")).toBeNull();
    vi.mocked(api.updateSceneImages).mockResolvedValue({ images: [] });
    await push(imageEvent({ ...MAP, id: "i2", z: 1 }, 2));
    await push(imageEvent({ ...MAP, id: "i3", z: 2, locked: true }, 3));
    await select("i2", "i1", "i3");
    expect(menu()).toBeNull();
    await openMenu();
    expect(host.querySelector(".image-menu")?.textContent).toContain(
      m.map_images_selected({ count: 3 }),
    );
    expect(menu()?.getAttribute("role")).toBe("menu");
    // Without the locked one, and keeping their own order.
    await click(m.map_image_front());
    expect(changes()).toEqual([
      { image_id: "i1", order: "front" },
      { image_id: "i2", order: "front" },
    ]);
    // Choosing something closes it.
    expect(menu()).toBeNull();
    await openMenu();
    await click(m.map_image_back());
    expect(changes()).toEqual([
      { image_id: "i2", order: "back" },
      { image_id: "i1", order: "back" },
    ]);
    await openMenu();
    await click(m.map_image_lock());
    expect(changes()).toEqual([
      { image_id: "i1", locked: true },
      { image_id: "i2", locked: true },
    ]);
    await press(host.querySelector("canvas"), { key: "Delete" });
    expect(api.deleteSceneImages).toHaveBeenCalledWith("game-1", "s1", {
      image_ids: ["i1", "i2"],
    });

    await select("i3");
    await openMenu();
    expect(button(m.map_image_delete())?.disabled).toBe(true);
    await click(m.map_image_unlock());
    expect(changes()).toEqual([{ image_id: "i3", locked: false }]);
  });

  it("closes the menu with Escape, a press elsewhere or another selection", async () => {
    await show("gm");
    await select("i1");
    await openMenu();
    await press(menu(), { key: "Escape" });
    expect(menu()).toBeNull();
    await openMenu();
    host.querySelector("canvas")?.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    await flush();
    expect(menu()).toBeNull();
    await openMenu();
    await select();
    await select("i1");
    expect(menu()).toBeNull();
  });

  it("walks the menu with the arrows and deletes with Delete", async () => {
    await show("gm");
    await select("i1");
    await openMenu();
    await press(menu(), { key: "ArrowDown" });
    expect(document.activeElement?.textContent).toBe(m.map_image_front());
    await press(document.activeElement, { key: "ArrowUp" });
    expect(document.activeElement?.textContent).toContain(m.map_image_delete());
    await press(document.activeElement, { key: "Delete" });
    expect(api.deleteSceneImages).toHaveBeenCalledWith("game-1", "s1", { image_ids: ["i1"] });
    expect(menu()).toBeNull();
  });

  it("moves several images in one change", async () => {
    await show("gm");
    await push(imageEvent({ ...MAP, id: "i2", rect: at(4) }, 2));
    vi.mocked(api.updateSceneImages).mockRejectedValueOnce(
      new ApiRequestError(409, "scene_image_locked", ""),
    );
    renderer().onMoveImages?.([
      { id: "i1", rect: at(1) },
      { id: "i2", rect: at(5) },
    ]);
    await flush();
    expect(api.updateSceneImages).toHaveBeenCalledTimes(1);
    expect(changes()).toEqual([
      { image_id: "i1", rect: at(1) },
      { image_id: "i2", rect: at(5) },
    ]);
    await flush();
    // Refused: both go back.
    expect(xs()).toEqual([0, 4]);
  });

  it("undoes with Ctrl+Z wherever the focus is, but not while typing", async () => {
    await show("gm");
    const ctrlZ = { key: "z", ctrlKey: true };
    await press(document.body, ctrlZ);
    expect(api.undoSceneEdit).not.toHaveBeenCalled();
    await push({ type: "scene_undo", data: { scene_id: "s1", undo: "image_deleted" } });
    // No button for it.
    expect(host.querySelector(".image-menu")).toBeNull();
    await press(host.querySelector("canvas"), ctrlZ);
    await press(document.body, ctrlZ);
    expect(api.undoSceneEdit).toHaveBeenCalledTimes(2);
    const field = document.createElement("input");
    host.append(field);
    await press(field, ctrlZ);
    await press(document.body, { ...ctrlZ, shiftKey: true });
    expect(api.undoSceneEdit).toHaveBeenCalledTimes(2);
  });

  it("places what is dragged from the sidebar where it is dropped", async () => {
    await show("gm");
    const asset = drag("drop");
    dragToMap(asset, "asset", "a7");
    await drop(asset);
    expect(api.placeSceneImage).toHaveBeenLastCalledWith("game-1", "s1", {
      source: { type: "asset", data: { asset_id: "a7" } },
      x: 2,
      y: 1,
      free: false,
    });
    // A picture dragged out of a window comes with a file, too: it isn't an upload.
    vi.mocked(api.placeSceneImage).mockRejectedValueOnce(
      new ApiRequestError(422, "document_image_missing", ""),
    );
    const sheet = drag("drop", [new File(["x"], "blob.png")], { altKey: true, shiftKey: true });
    dragToMap(sheet, "document", "d1");
    await drop(sheet);
    expect(api.placeSceneImage).toHaveBeenLastCalledWith("game-1", "s1", {
      source: { type: "document", data: { document_id: "d1" } },
      x: 2,
      y: 1,
      free: true,
    });
    expect(host.querySelector("dialog")).toBeNull();
    expect(notice()).toContain(m.map_error_document_image());
  });

  it("asks before uploading a dropped file, then places it", async () => {
    await show("gm");
    const asset = { id: "a9", name: "mapa.png" } as Asset;
    vi.mocked(api.uploadAsset).mockResolvedValue(asset);
    const uploaded = vi.fn();
    const stop = onLibraryUpload(uploaded);
    const file = new File([new Uint8Array(2_500_000)], "mapa.png", { type: "image/png" });
    await drop(drag("drop", [file]));
    const dialog = host.querySelector("dialog");
    expect(dialog?.textContent).toContain("2,5 MB");
    expect(dialog?.textContent).toContain("mapa.png");
    expect(api.uploadAsset).not.toHaveBeenCalled();
    dialog?.querySelector<HTMLButtonElement>('button[type="submit"]')?.click();
    await vi.waitFor(() => expect(api.placeSceneImage).toHaveBeenCalled());
    expect(uploaded).toHaveBeenCalledWith(asset);
    expect(vi.mocked(api.placeSceneImage).mock.lastCall?.[2]).toMatchObject({ x: 2, y: 1 });
    await vi.waitFor(() => expect(host.querySelector("dialog")).toBeNull());
    stop();
  });

  it("refuses a file over the limit without asking", async () => {
    await show("gm");
    const file = new File(["x"], "enorme.png", { type: "image/png" });
    Object.defineProperty(file, "size", { value: 50_000_001 });
    await drop(drag("drop", [file]));
    const dialog = host.querySelector("dialog");
    expect(dialog?.textContent).toContain(m.image_error_too_large({ megabytes: 50 }));
    expect(dialog?.querySelector('button[type="submit"]')).toBeNull();
  });

  it("lets players place nothing, and never opens the file instead of the game", async () => {
    await show("player");
    expect(table.setEditable).toHaveBeenLastCalledWith(false);
    const event = drag("drop", [new File(["x"], "a.png")]);
    await drop(event);
    expect(event.defaultPrevented).toBe(true);
    expect(notice()).toContain(m.map_drop_gm_only());
    expect(host.querySelector("dialog")).toBeNull();
    const beside = drag("drop", [new File(["x"], "a.png")]);
    document.body.dispatchEvent(beside);
    expect(beside.defaultPrevented).toBe(true);
  });
});
