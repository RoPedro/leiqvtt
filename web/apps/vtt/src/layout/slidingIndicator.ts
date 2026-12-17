import { createEffect, onSettled } from "solid-js";

/**
 * A highlight element that slides between items (the active tool, the selected tab)
 * instead of jumping. Call inside a component; attach the returned refs.
 *
 * Position is written straight to the element's style: it is pure presentation and must
 * not go through reactive state. The CSS gives the indicator `position: absolute; left: 0`
 * and transitions `transform`/`width` once it has the `sliding-indicator--ready` class.
 */
export function createSlidingIndicator<K>(active: () => K, initial: K) {
  let container: HTMLElement | undefined;
  let indicator: HTMLElement | undefined;
  const items = new Map<K, HTMLElement>();
  // Last placed key, for re-placing on layout changes outside reactive scopes.
  let placed = initial;

  const move = (key: K) => {
    placed = key;
    const item = items.get(key);
    if (!item || !indicator) return;
    indicator.style.width = `${item.offsetWidth}px`;
    indicator.style.transform = `translateX(${item.offsetLeft}px)`;
  };

  createEffect(active, move);

  onSettled(() => {
    move(placed);
    // Enable the slide only after the first placement, so it doesn't fly in on load.
    const frame = requestAnimationFrame(() => indicator?.classList.add("sliding-indicator--ready"));
    // Stay aligned when the layout changes (panel resized, labels hidden, fonts loaded).
    const observer = new ResizeObserver(() => move(placed));
    if (container) observer.observe(container);
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  });

  return {
    containerRef: (element: HTMLElement) => {
      container = element;
    },
    indicatorRef: (element: HTMLElement) => {
      indicator = element;
    },
    itemRef: (key: K) => (element: HTMLElement) => {
      items.set(key, element);
    },
  };
}
