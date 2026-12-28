/** Ctrl+Z, or Cmd+Z on a Mac. With Shift it means redo elsewhere, so that isn't it. */
export function isUndoKey(event: KeyboardEvent): boolean {
  return event.key === "z" && (event.ctrlKey || event.metaKey) && !event.shiftKey;
}

/**
 * What a key press on the page undoes: a change in the viewed scene (`map`) or to the list of
 * scenes. Nothing in text fields and windows. The focus alone can't tell: it is lost whenever
 * the button just pressed goes away, so an open Scenes panel gets what isn't on the map.
 */
export function undoTarget(event: KeyboardEvent): "map" | "scenes" | undefined {
  if (!isUndoKey(event) || event.defaultPrevented) return undefined;
  const at = event.target instanceof Element ? event.target : null;
  if (at?.closest("input, textarea, select, dialog, .doc-window")) return undefined;
  if (at?.closest(".stage__canvas, .image-menu")) return "map";
  const panel =
    at?.closest(".scenes-panel") ?? document.querySelector(".scenes-panel:not([inert])");
  return panel ? "scenes" : "map";
}
