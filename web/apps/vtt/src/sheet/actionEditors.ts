// Attack and spell editor windows open on screen. They float over the game like
// document windows and share their stacking order.

import type { SheetActionKind } from "@leiqvtt/client-sdk";
import { createSignal } from "solid-js";
import { raiseZ } from "../documents";

export interface ActionEditor {
  /** Unique per window: the action's id, or `new:{n}` for a new one. */
  key: string;
  gameId: string;
  documentId: string;
  kind: SheetActionKind;
  /** Missing when creating. */
  actionId?: string | undefined;
  z: number;
}

const [editors, setEditors] = createSignal<ActionEditor[]>([]);
let created = 0;

export { editors as actionEditors };

/** Opens the editor of an action (or a new one), or brings it to the front. */
export function openActionEditor(target: {
  gameId: string;
  documentId: string;
  kind: SheetActionKind;
  actionId?: string;
}): void {
  const z = raiseZ();
  const key = target.actionId ?? `new:${++created}`;
  const existing = editors().find((each) => each.key === key);
  if (existing) {
    setEditors(editors().map((each) => (each === existing ? { ...each, z } : each)));
    return;
  }
  setEditors([...editors(), { ...target, key, z }]);
}

export function closeActionEditor(key: string): void {
  setEditors(editors().filter((each) => each.key !== key));
}

export function focusActionEditor(key: string): void {
  const z = raiseZ();
  setEditors(editors().map((each) => (each.key === key ? { ...each, z } : each)));
}

/** Closes every editor (leaving the game). */
export function closeAllActionEditors(): void {
  setEditors([]);
}
