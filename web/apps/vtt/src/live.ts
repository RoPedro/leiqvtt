// One live connection per open game (`/api/v1/ws`), shared by everything that listens:
// chat, documents, game settings. It opens with the first listener and closes with the
// last. Subscribe from `onSettled` (the client reports its status right away, and Solid 2
// forbids signal writes from a component body).

import { RealtimeClient, type RealtimeStatus, type ServerFrame } from "@leiqvtt/client-sdk";
import { createSignal } from "solid-js";
import { api } from "./api";
import { sessionToken } from "./auth";

type Listener = (frame: ServerFrame) => void;

interface Connection {
  client: RealtimeClient;
  listeners: Set<Listener>;
}

const connections = new Map<string, Connection>();
const [status, setStatus] = createSignal<RealtimeStatus>("closed");

/** The live connection's state, for the game screen's indicators. */
export { status as liveStatus };

/**
 * Listens to a game's frames until the returned function is called. After every
 * (re)connection listeners receive `welcome`: reload what may have been missed.
 */
export function subscribeGame(gameId: string, listener: Listener): () => void {
  let connection = connections.get(gameId);
  if (!connection) {
    const token = sessionToken();
    if (!token) return () => undefined;
    const listeners = new Set<Listener>();
    connection = {
      listeners,
      client: new RealtimeClient({
        url: api.realtimeUrl(),
        token,
        campaignId: gameId,
        onFrame: (frame) => {
          for (const each of listeners) each(frame);
        },
        onStatus: setStatus,
      }),
    };
    connections.set(gameId, connection);
  }
  const current = connection;
  current.listeners.add(listener);
  return () => {
    current.listeners.delete(listener);
    if (current.listeners.size === 0) {
      current.client.close();
      connections.delete(gameId);
    }
  };
}
