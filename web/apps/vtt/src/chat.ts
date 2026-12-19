// A game's chat (docs/TODO.md §7): the history from REST, then new entries live over the
// shared game connection (live.ts). The server already filtered both to what this user may see.

import type { ChatEntry, RealtimeStatus } from "@leiqvtt/client-sdk";
import { createSignal, onSettled } from "solid-js";
import { api } from "./api";
import { liveStatus, subscribeGame } from "./live";

/** How many entries the panel keeps; older ones scroll away (the server has them all). */
const KEEP = 300;

export interface GameChat {
  entries: () => ChatEntry[];
  status: () => RealtimeStatus;
  loadFailed: () => boolean;
  send: (text: string) => Promise<void>;
}

/** Opens the chat of a game for as long as the calling component lives. */
export function useGameChat(gameId: string): GameChat {
  const [entries, setEntries] = createSignal<ChatEntry[]>([]);
  const [loadFailed, setLoadFailed] = createSignal(false);

  // Entries can arrive twice (history and socket around a reconnect): keep one of each.
  const add = (incoming: ChatEntry[]) => {
    const known = new Set(entries().map((entry) => entry.id));
    const fresh = incoming.filter((entry) => !known.has(entry.id));
    if (fresh.length === 0) return;
    const next = [...entries(), ...fresh].sort((a, b) => (a.id < b.id ? -1 : 1));
    setEntries(next.slice(-KEEP));
  };

  const loadHistory = async () => {
    try {
      add((await api.chatHistory(gameId)).entries);
      setLoadFailed(false);
    } catch {
      setLoadFailed(true);
    }
  };

  onSettled(() =>
    subscribeGame(gameId, (frame) => {
      if (frame.type === "chat") add([frame.data.entry]);
      // After (re)connecting, fetch what may have been missed while away.
      if (frame.type === "welcome") void loadHistory();
    }),
  );

  return {
    entries,
    status: liveStatus,
    loadFailed,
    send: async (text) => {
      add([await api.sendChat(gameId, { text })]);
    },
  };
}
