// Dragging things from the sidebar and from document windows onto the map (docs/TODO.md §9).

import type { ImageSource } from "@leiqvtt/client-sdk";

const TYPES = {
  asset: "application/x-leiqvtt-asset",
  document: "application/x-leiqvtt-document",
} as const;

/** For `dragstart`: what is dropped is this image, or this document's. */
export function dragToMap(event: DragEvent, kind: keyof typeof TYPES, id: string): void {
  if (!event.dataTransfer) return;
  event.dataTransfer.setData(TYPES[kind], id);
  event.dataTransfer.effectAllowed = "copy";
}

/**
 * What a drag holds. Ours goes first: browsers may offer a dragged picture as a file, too.
 * Before the drop, only the kind can be read.
 */
export function dragKind(event: DragEvent): "ours" | "files" | undefined {
  const types = event.dataTransfer?.types ?? [];
  if (types.includes(TYPES.asset) || types.includes(TYPES.document)) return "ours";
  return types.includes("Files") ? "files" : undefined;
}

export function droppedSource(event: DragEvent): ImageSource | undefined {
  const asset = event.dataTransfer?.getData(TYPES.asset);
  if (asset) return { type: "asset", data: { asset_id: asset } };
  const document = event.dataTransfer?.getData(TYPES.document);
  if (document) return { type: "document", data: { document_id: document } };
  return undefined;
}
