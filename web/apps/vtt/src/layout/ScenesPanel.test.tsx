import { ApiRequestError, type SceneList, type ServerFrame } from "@leiqvtt/client-sdk";
import { createTabletop } from "@leiqvtt/tabletop";
import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { subscribeGame } from "../live";
import { m } from "../paraglide/messages.js";
import { useGameScenes } from "../scenes";
import type { Role } from "../session";
import { SceneCanvas, SceneNotice } from "./SceneStage";
import { ToolsBar } from "./ToolsBar";
import { ZoomControls } from "./ZoomControls";

vi.mock("../api", () => ({
  api: {
    createScene: vi.fn(),
    updateScene: vi.fn(),
    deleteScene: vi.fn(),
    orderScenes: vi.fn(),
    moveToScene: vi.fn(),
    viewScene: vi.fn(),
    undoScenes: vi.fn(),
    undoSceneEdit: vi.fn(async () => {}),
  },
}));
// jsdom has no WebGL: a stand-in for the renderer.
const table = vi.hoisted(() => ({
  resize: vi.fn(),
  setScene: vi.fn(),
  setTool: vi.fn(),
  setEditable: vi.fn(),
  fit: vi.fn(),
  zoomTo: vi.fn(),
  zoomBy: vi.fn(),
  dispose: vi.fn(),
}));
vi.mock("@leiqvtt/tabletop", () => ({ createTabletop: vi.fn(async () => table) }));
vi.mock("@leiqvtt/geometry-wasm", () => ({ loadGeometry: vi.fn(async () => {}) }));
vi.mock("../live", () => ({ subscribeGame: vi.fn(() => () => {}) }));

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
const scene = (id: string, name: string, open = false) => ({
  id,
  campaign_id: "game-1",
  name,
  public: open,
  grid: { color: "#ffffff", opacity: 10 },
});
const VILLAGE = scene("s1", "Vila");
const TOWER = scene("s2", "Torre", true);
const GM_LIST: SceneList = {
  scenes: [VILLAGE, TOWER],
  current_scene_id: "s2",
  home_scene_id: "s1",
  gm: {
    players: [
      { user_id: "u1", display_name: "Ana", scene_id: "s1" },
      { user_id: "u2", display_name: "Bia", scene_id: "s2" },
    ],
    undo: { action: "renamed", scene_name: "Vila", expires: null },
  },
};
const PLAYER_LIST: SceneList = { ...GM_LIST, current_scene_id: "s1", gm: null };

function Game(props: { role: Role }) {
  useGameScenes("game-1");
  return (
    <>
      <SceneCanvas role={props.role} gameId="game-1" />
      <SceneNotice role={props.role} gameId="game-1" />
      <ToolsBar role={props.role} gameId="game-1" />
      <ZoomControls />
    </>
  );
}

describe("scenes", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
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
  const welcome = (scenes: SceneList, readOnly = false): ServerFrame => {
    const viewed = scenes.scenes.find((each) => each.id === scenes.current_scene_id);
    return {
      type: "welcome",
      data: {
        user: { id: "u", username: "u", display_name: "U", role: "player", campaign_id: "game-1" },
        scenes,
        scene: viewed
          ? { scene: viewed, seq: 3, read_only: readOnly, images: [], undo: null }
          : null,
      },
    };
  };
  const show = async (role: Role, first: ServerFrame) => {
    dispose = render(() => <Game role={role} />, host);
    await flush();
    await push(first);
  };
  const button = (label: string) => {
    const found = [...host.querySelectorAll("button")].find(
      (each) => each.textContent?.trim() === label || each.getAttribute("aria-label") === label,
    );
    if (!found) throw new Error(`no button ${label}`);
    return found;
  };
  const click = async (label: string) => {
    button(label).click();
    await flush();
  };
  const panel = () => host.querySelector("#scenes-panel");
  const stage = () => host.querySelector(".stage__placeholder")?.textContent;
  const map = () => host.querySelector("canvas")?.getAttribute("aria-label");
  /** Waits for the renderer, which loads after the page. */
  const started = async () => {
    await vi.waitFor(() => expect(table.setScene).toHaveBeenCalled());
    await flush();
  };
  const notice = () => host.querySelector(".stage__notices")?.textContent ?? "";

  it("opens from the bar, and Escape gives the focus back", async () => {
    await show("gm", welcome(GM_LIST));
    expect(panel()?.getAttribute("aria-hidden")).toBe("true");
    await click(m.tool_scenes());
    expect(panel()?.getAttribute("aria-hidden")).toBe("false");
    panel()?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(panel()?.getAttribute("aria-hidden")).toBe("true");
    expect(document.activeElement).toBe(button(m.tool_scenes()));
  });

  it("gives players the scenes to open, and nothing to manage", async () => {
    await show("player", welcome(PLAYER_LIST));
    const rows = [...(panel()?.querySelectorAll(".scene-row") ?? [])];
    expect(rows.map((row) => row.querySelector(".scene-row__name")?.textContent)).toEqual([
      "Vila",
      "Torre",
    ]);
    expect(panel()?.querySelectorAll("button")).toHaveLength(2);
    expect(panel()?.querySelector("form")).toBeNull();
    rows[1]?.querySelector("button")?.click();
    await flush();
    expect(api.viewScene).toHaveBeenCalledWith("game-1", "s2");
  });

  it("moves everyone or one player, and shows only who is elsewhere", async () => {
    await show("gm", welcome(GM_LIST));
    await click(m.scene_actions({ name: "Vila" }));
    expect(() => button(m.scene_move_one({ name: "Ana" }))).toThrow();
    await click(m.scene_move_one({ name: "Bia" }));
    expect(api.moveToScene).toHaveBeenLastCalledWith("game-1", "s1", { user_ids: ["u2"] });
    await click(m.scene_move_all());
    expect(api.moveToScene).toHaveBeenLastCalledWith("game-1", "s1", {});
    await click(m.scene_move_down());
    expect(api.orderScenes).toHaveBeenCalledWith("game-1", { scene_ids: ["s2", "s1"] });
  });

  it("changes how the grid looks", async () => {
    await show("gm", welcome(GM_LIST));
    await click(m.scene_actions({ name: "Vila" }));
    const change = async (selector: string, value: string) => {
      const field = panel()?.querySelector<HTMLInputElement>(selector);
      if (!field) throw new Error(`no ${selector}`);
      field.value = value;
      field.dispatchEvent(new Event("change", { bubbles: true }));
      await flush();
    };
    await change('input[type="range"]', "60");
    expect(api.updateScene).toHaveBeenLastCalledWith("game-1", "s1", {
      grid: { color: "#ffffff", opacity: 60 },
    });
    await change('input[type="color"]', "#ff0000");
    expect(api.updateScene).toHaveBeenLastCalledWith("game-1", "s1", {
      grid: { color: "#ff0000", opacity: 10 },
    });
  });

  it("keeps the new name in the field when the server refuses it", async () => {
    vi.mocked(api.createScene).mockRejectedValueOnce(
      new ApiRequestError(422, "scene_name_too_long", ""),
    );
    await show("gm", welcome(GM_LIST));
    const field = panel()?.querySelector<HTMLInputElement>('input[name="name"]');
    if (!field) throw new Error("no field");
    field.value = "Caverna";
    await click(m.scene_create());
    expect(field.value).toBe("Caverna");
    expect(panel()?.querySelector('[role="alert"]')?.textContent).toBe(
      m.scene_error_name_too_long(),
    );
    await click(m.scene_create());
    expect(api.createScene).toHaveBeenLastCalledWith("game-1", { name: "Caverna" });
    expect(field.value).toBe("");
  });

  const ctrlZ = async (target: Element | null | undefined) => {
    target?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "z", ctrlKey: true, bubbles: true, cancelable: true }),
    );
    await flush();
  };

  it("undoes with Ctrl+Z, but not while typing", async () => {
    await show("gm", welcome(GM_LIST));
    await ctrlZ(document.body);
    expect(api.undoScenes).not.toHaveBeenCalled(); // closed: that is the map's
    await click(m.tool_scenes());
    expect(panel()?.querySelector(".undo-deletion")).toBeNull();
    await ctrlZ(panel());
    expect(api.undoScenes).toHaveBeenCalledTimes(1);
    await ctrlZ(panel()?.querySelector("input"));
    expect(api.undoScenes).toHaveBeenCalledTimes(1);
    // The button just pressed went away, and the focus with it.
    await ctrlZ(document.body);
    expect(api.undoScenes).toHaveBeenCalledTimes(2);
    await ctrlZ(host.querySelector("canvas"));
    expect(api.undoScenes).toHaveBeenCalledTimes(2);
  });

  it("undoes a change to the grid in the scene's own history", async () => {
    await show("gm", welcome(GM_LIST));
    panel()?.querySelectorAll<HTMLButtonElement>("button[aria-expanded]")[1]?.click();
    await flush();
    await ctrlZ(panel()?.querySelector('input[type="range"]'));
    expect(api.undoSceneEdit).toHaveBeenCalledWith("game-1", "s2");
    expect(api.undoScenes).not.toHaveBeenCalled();
  });

  it("offers to bring back a deleted scene while there is time", async () => {
    await show("gm", welcome(GM_LIST));
    const deleted = (left_ms: number): ServerFrame => ({
      type: "scenes_changed",
      data: {
        scenes: {
          ...GM_LIST,
          gm: {
            players: [],
            undo: {
              action: "deleted",
              scene_name: "Covil",
              expires: { left_ms, total_ms: 60_000 },
            },
          },
        },
      },
    });
    const offer = () => panel()?.querySelector<HTMLButtonElement>(".undo-deletion");
    await push(deleted(200));
    const first = offer();
    expect(first?.textContent).toBe(m.scene_undo_deleted({ name: "Covil" }));
    expect(
      Number.parseInt(first?.querySelector("rect")?.style.animationDelay ?? "", 10),
    ).toBeLessThan(-59_700);
    // The same list again doesn't start the clock over.
    await push(deleted(190));
    expect(offer()).toBe(first);
    first?.click();
    await flush();
    expect(api.undoScenes).toHaveBeenCalledTimes(1);
    await vi.waitFor(() => expect(offer()).toBeFalsy());
  });

  it("trims a long name on the undo button", async () => {
    await show("gm", welcome(GM_LIST));
    const deleted = async (scene_name: string) => {
      const undo = {
        action: "deleted" as const,
        scene_name,
        expires: { left_ms: 9000, total_ms: 9000 },
      };
      await push({
        type: "scenes_changed",
        data: { scenes: { ...GM_LIST, gm: { players: [], undo } } },
      });
      return panel()?.querySelector(".undo-deletion")?.textContent;
    };
    const whole = "x".repeat(25);
    expect(await deleted(whole)).toBe(m.scene_undo_deleted({ name: whole }));
    expect(await deleted(`${whole}y`)).toBe(m.scene_undo_deleted({ name: `${whole}...` }));
  });

  it("follows the viewed scene and whether it is read-only", async () => {
    await show("player", welcome(PLAYER_LIST, true));
    expect(map()).toBe("Vila");
    expect(notice()).toContain(m.scene_read_only());
    await push({ type: "scene_access", data: { scene_id: "s1", read_only: false } });
    expect(notice()).toBe("");

    const renamed = (name: string, seq: number): ServerFrame => ({
      type: "scene_event",
      data: {
        scene_id: "s1",
        seq,
        event: { type: "scene_changed", data: { scene: { ...VILLAGE, name } } },
      },
    });
    await push(renamed("Aldeia", 4));
    expect(map()).toBe("Aldeia");
    // Already included in what we have.
    await push(renamed("Antiga", 4));
    expect(map()).toBe("Aldeia");

    await push({ type: "scene_opened", data: { snapshot: null } });
    expect(stage()).toBe(m.scene_none_player());
  });

  it("warns the GM that being away pauses the party", async () => {
    await show("gm", welcome(GM_LIST));
    expect(notice()).toContain(m.scene_party_paused({ name: "Vila" }));
    await click(m.scene_go_to_party());
    expect(api.viewScene).toHaveBeenCalledWith("game-1", "s1");
    await push({
      type: "scene_opened",
      data: { snapshot: { scene: VILLAGE, seq: 3, read_only: false, images: [], undo: null } },
    });
    expect(notice()).toBe("");
  });

  it("gives the renderer the scene being viewed, and stops it with the screen", async () => {
    await show("player", welcome(PLAYER_LIST));
    await started();
    expect(table.setScene).toHaveBeenLastCalledWith(expect.objectContaining({ id: "s1" }));
    await push({
      type: "scene_opened",
      data: { snapshot: { scene: TOWER, seq: 1, read_only: false, images: [], undo: null } },
    });
    expect(table.setScene).toHaveBeenLastCalledWith(expect.objectContaining({ id: "s2" }));
    // A new name isn't another scene.
    await push({
      type: "scene_event",
      data: {
        scene_id: "s2",
        seq: 2,
        event: { type: "scene_changed", data: { scene: { ...TOWER, name: "Farol" } } },
      },
    });
    expect(table.setScene).toHaveBeenLastCalledWith(expect.objectContaining({ id: "s2" }));
    dispose?.();
    dispose = undefined;
    expect(table.dispose).toHaveBeenCalledTimes(1);
  });

  it("zooms with the controls, which are there only with a scene", async () => {
    await show("player", welcome(PLAYER_LIST));
    await started();
    await click(m.zoom_fit());
    expect(table.fit).toHaveBeenCalledTimes(1);
    await click(m.zoom_in());
    expect(table.zoomBy.mock.lastCall?.[0]).toBeGreaterThan(1);
    await click(m.zoom_out());
    expect(table.zoomBy.mock.lastCall?.[0]).toBeLessThan(1);
    // The renderer says what the zoom is now.
    vi.mocked(createTabletop).mock.lastCall?.[1].onZoom?.(0.5);
    await flush();
    const slider = host.querySelector<HTMLInputElement>(".zoom-controls__slider");
    expect(slider?.valueAsNumber).toBeCloseTo(-1);
    const percent = host.querySelector<HTMLButtonElement>(".zoom-controls__percent");
    expect(percent?.textContent).toContain("50");
    percent?.click();
    expect(table.zoomTo).toHaveBeenLastCalledWith(1);
    await push({ type: "scene_opened", data: { snapshot: null } });
    expect(host.querySelector(".zoom-controls")).toBeNull();
  });

  it("tells the renderer whether the select tool is on", async () => {
    await show("player", welcome(PLAYER_LIST));
    await started();
    expect(table.setTool).toHaveBeenLastCalledWith("select");
    await click(m.tool_ruler());
    expect(table.setTool).toHaveBeenLastCalledWith("move");
    await click(m.tool_select());
    expect(table.setTool).toHaveBeenLastCalledWith("select");
  });

  it("says so when the map can't start", async () => {
    vi.mocked(createTabletop).mockRejectedValueOnce(new Error("no WebGL"));
    const logged = vi.spyOn(console, "error").mockImplementation(() => {});
    await show("player", welcome(PLAYER_LIST));
    await vi.waitFor(() => expect(stage()).toBe(m.canvas_failed()));
    logged.mockRestore();
  });
});
