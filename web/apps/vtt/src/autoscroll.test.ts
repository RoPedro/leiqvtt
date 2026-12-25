import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { autoscrollSpeed, installAutoscroll, needsAutoscroll } from "./autoscroll";

describe("middle-click scrolling", () => {
  let uninstall: () => void;
  let frames: FrameRequestCallback[];
  let now: number;

  beforeEach(() => {
    frames = [];
    now = 0;
    vi.stubGlobal("requestAnimationFrame", (run: FrameRequestCallback) => frames.push(run));
    vi.stubGlobal("cancelAnimationFrame", () => {
      frames = [];
    });
    document.body.innerHTML = `
      <div id="panel" style="overflow-y: auto">
        <div id="wide" style="overflow-x: auto; overflow-y: hidden"><button id="row">Row</button></div>
        <a id="link" href="/x">Link</a>
      </div>
      <button id="outside">Outside</button>`;
    // jsdom has no layout: say what overflows.
    size("panel", { scrollHeight: 2000, clientHeight: 300 });
    size("wide", { scrollWidth: 900, clientWidth: 300 });
    uninstall = installAutoscroll();
  });

  afterEach(() => {
    uninstall();
    vi.unstubAllGlobals();
    document.body.innerHTML = "";
  });

  const get = (id: string) => document.getElementById(id) as HTMLElement;
  const size = (id: string, values: Record<string, number>) => {
    for (const [name, value] of Object.entries(values))
      Object.defineProperty(get(id), name, { value, configurable: true });
  };
  const fire = (id: string, type: string, init: MouseEventInit = {}) => {
    const event = new MouseEvent(type, { bubbles: true, cancelable: true, ...init });
    get(id).dispatchEvent(event);
    return event;
  };
  const press = (id: string, button: number, at = 100) => {
    fire(id, "pointerdown", { button, clientX: at, clientY: at });
    return fire(id, "mousedown", { button, clientX: at, clientY: at });
  };
  const run = (count = 10) => {
    for (let i = 0; i < count; i += 1) {
      now += 16;
      for (const frame of frames.splice(0)) frame(now);
    }
  };

  it("scrolls the panel under the click while the pointer is away from it", () => {
    expect(press("row", 1).defaultPrevented).toBe(true); // the browser's own stays off
    fire("row", "mouseup", { button: 1 });
    run();
    expect(get("panel").scrollTop).toBe(0);
    // Over something else by now: it still scrolls what was clicked.
    fire("outside", "pointermove", { clientX: 100, clientY: 220 });
    run();
    expect(get("panel").scrollTop).toBeGreaterThan(0);
    expect(get("wide").scrollLeft).toBe(0);
  });

  it("scrolls a wide table sideways and the panel around it up and down", () => {
    press("row", 1);
    fire("row", "pointermove", { clientX: 220, clientY: 220 });
    run();
    expect(get("wide").scrollLeft).toBeGreaterThan(0);
    expect(get("panel").scrollTop).toBeGreaterThan(0);
  });

  it("ends with the next press, which clicks nothing", () => {
    const clicked = vi.fn();
    get("row").addEventListener("click", clicked);
    press("row", 1);
    fire("row", "mouseup", { button: 1 });
    fire("row", "pointermove", { clientX: 100, clientY: 220 });
    run();
    const before = get("panel").scrollTop;
    press("row", 0);
    fire("row", "click");
    run();
    expect(get("panel").scrollTop).toBe(before);
    expect(clicked).not.toHaveBeenCalled();
    expect(document.querySelector(".autoscroll-marker")).toBeNull();
    // The one after that works as usual.
    press("row", 0);
    fire("row", "click");
    expect(clicked).toHaveBeenCalledTimes(1);
  });

  it("ends on release when the button was held while moving", () => {
    press("row", 1);
    fire("row", "pointermove", { clientX: 100, clientY: 220 });
    run();
    const before = get("panel").scrollTop;
    expect(before).toBeGreaterThan(0);
    fire("row", "mouseup", { button: 1 });
    run();
    expect(get("panel").scrollTop).toBe(before);
  });

  it("leaves links and places that don't scroll to the browser", () => {
    expect(press("link", 1).defaultPrevented).toBe(false);
    expect(press("outside", 1).defaultPrevented).toBe(false);
    expect(document.querySelector(".autoscroll-marker")).toBeNull();
  });

  it("doesn't move near the start point, and moves faster further away", () => {
    expect(autoscrollSpeed(10)).toBe(0);
    expect(autoscrollSpeed(-60)).toBeLessThan(0);
    expect(autoscrollSpeed(200)).toBeGreaterThan(autoscrollSpeed(60));
  });

  it("is only for Chromium on Windows", () => {
    const chromium = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/159.0.0.0 Safari/537.36";
    expect(needsAutoscroll(chromium)).toBe(true);
    expect(needsAutoscroll("Mozilla/5.0 (X11; Linux x86_64) Chrome/159.0.0.0")).toBe(false);
    expect(needsAutoscroll("Mozilla/5.0 (Windows NT 10.0; rv:140.0) Firefox/140.0")).toBe(false);
  });
});
