// Middle-click scrolling (click the wheel, then move the mouse), done by the app.
//
// Chromium on Windows has its own, but with the page zoomed it looks for what to scroll at
// the click's position divided by the zoom: at 125% a click on the right sidebar finds
// nothing to scroll, and at 150% it scrolls a sheet on the left. Seen in Chromium 159
// (Brave and Edge), also on a plain page. Other browsers and systems keep their own.

/** How far the pointer moves before anything scrolls, in CSS pixels. */
const DEAD_ZONE = 15;
/** Speed curve close to Chromium's: slow near the start point, fast far from it. */
const SPEED_FACTOR = 0.00004;
const SPEED_EXPONENT = 2.2;
/** Longest frame counted, so a stalled tab doesn't jump. */
const FRAME_MAX_MS = 50;

/** Scroll speed in pixels per millisecond, for a distance from the start point. */
export function autoscrollSpeed(distance: number): number {
  const size = Math.abs(distance);
  if (size <= DEAD_ZONE) return 0;
  return Math.sign(distance) * SPEED_FACTOR * size ** SPEED_EXPONENT;
}

/** Whether this browser has the bug worked around here. */
export function needsAutoscroll(userAgent: string): boolean {
  return /Windows/.test(userAgent) && /Chrome\//.test(userAgent);
}

/** The nearest element around `from` that can scroll along an axis. */
function scroller(from: Element, axis: "x" | "y"): Element | undefined {
  for (let el: Element | null = from; el; el = el.parentElement) {
    const overflows =
      axis === "y" ? el.scrollHeight > el.clientHeight : el.scrollWidth > el.clientWidth;
    if (!overflows) continue;
    const style = getComputedStyle(el);
    const overflow = axis === "y" ? style.overflowY : style.overflowX;
    if (overflow === "auto" || overflow === "scroll") return el;
  }
  return undefined;
}

interface Active {
  startX: number;
  startY: number;
  x: number;
  y: number;
  /** The pointer left the dead zone while the button was still down. */
  dragged: boolean;
  held: boolean;
  vertical: Element | undefined;
  horizontal: Element | undefined;
  marker: HTMLElement;
  frame: number;
  last: number | undefined;
}

/** Turns middle-click scrolling on for the whole page. Returns how to turn it off. */
export function installAutoscroll(): () => void {
  let active: Active | undefined;
  /** The press that ended a scroll does nothing else: its click is dropped too. */
  let swallowing = false;

  const stop = () => {
    if (!active) return;
    cancelAnimationFrame(active.frame);
    active.marker.remove();
    delete document.documentElement.dataset.autoscroll;
    active = undefined;
  };

  const step = (now: number) => {
    if (!active) return;
    const { vertical, horizontal } = active;
    if (!(vertical ?? horizontal)?.isConnected) {
      stop();
      return;
    }
    const elapsed = active.last === undefined ? 0 : Math.min(now - active.last, FRAME_MAX_MS);
    active.last = now;
    // The browser keeps fractions of a pixel in scrollTop, so slow speeds add up.
    if (vertical) vertical.scrollTop += autoscrollSpeed(active.y - active.startY) * elapsed;
    if (horizontal) horizontal.scrollLeft += autoscrollSpeed(active.x - active.startX) * elapsed;
    active.frame = requestAnimationFrame(step);
  };

  const swallow = (event: Event) => {
    event.preventDefault();
    event.stopImmediatePropagation();
  };

  const onPointerDown = (event: PointerEvent) => {
    swallowing = active !== undefined;
    if (!swallowing) return;
    stop();
    swallow(event);
  };

  const onMouseDownCapture = (event: MouseEvent) => {
    if (swallowing) swallow(event);
  };

  const onClick = (event: MouseEvent) => {
    if (swallowing) swallow(event);
  };

  const onMouseDown = (event: MouseEvent) => {
    if (event.button !== 1 || event.defaultPrevented) return;
    const target = event.target;
    // A middle click on a link opens it in a new tab.
    if (!(target instanceof Element) || target.closest("a[href]")) return;
    const vertical = scroller(target, "y");
    const horizontal = scroller(target, "x");
    if (!vertical && !horizontal) return;
    event.preventDefault(); // not the browser's own

    const marker = document.createElement("div");
    marker.className = "autoscroll-marker";
    marker.setAttribute("aria-hidden", "true");
    marker.style.left = `${event.clientX}px`;
    marker.style.top = `${event.clientY}px`;
    document.body.append(marker);
    document.documentElement.dataset.autoscroll = "";
    active = {
      startX: event.clientX,
      startY: event.clientY,
      x: event.clientX,
      y: event.clientY,
      dragged: false,
      held: true,
      vertical,
      horizontal,
      marker,
      frame: requestAnimationFrame(step),
      last: undefined,
    };
  };

  const onPointerMove = (event: PointerEvent) => {
    if (!active) return;
    active.x = event.clientX;
    active.y = event.clientY;
    const distance = Math.max(
      Math.abs(active.x - active.startX),
      Math.abs(active.y - active.startY),
    );
    if (active.held && distance > DEAD_ZONE) active.dragged = true;
  };

  // Held and dragged: letting go ends it. Just clicked: it goes on until the next press.
  const onMouseUp = (event: MouseEvent) => {
    if (!active || event.button !== 1) return;
    if (active.dragged) stop();
    else active.held = false;
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (!active) return;
    stop();
    if (event.key === "Escape") swallow(event); // it only ends the scroll
  };

  const listeners = new AbortController();
  const capture = { capture: true, signal: listeners.signal };
  window.addEventListener("pointerdown", onPointerDown, capture);
  window.addEventListener("mousedown", onMouseDownCapture, capture);
  window.addEventListener("click", onClick, capture);
  window.addEventListener("auxclick", onClick, capture);
  window.addEventListener("pointermove", onPointerMove, capture);
  window.addEventListener("mouseup", onMouseUp, capture);
  window.addEventListener("keydown", onKeyDown, capture);
  window.addEventListener("wheel", stop, { ...capture, passive: true });
  window.addEventListener("blur", stop, { signal: listeners.signal });
  document.addEventListener("mousedown", onMouseDown, { signal: listeners.signal });
  return () => {
    stop();
    listeners.abort();
  };
}
