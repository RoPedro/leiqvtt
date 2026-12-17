import { createSignal } from "solid-js";
import { uuidv7 } from "../uuid";
import { loadJson, saveJson } from "./storage";

/** MOCK: a game (a table/campaign). Saved only in this browser until the server has games. */
export interface Game {
  id: string;
  name: string;
  description: string;
  created_at: string;
  updated_at: string;
}

const [games, setGames] = createSignal<Game[]>(loadJson<Game[]>("games", []));

export { games };

function store(next: Game[]): void {
  setGames(next);
  saveJson("games", next);
}

export function findGame(id: string): Game | undefined {
  return games().find((game) => game.id === id);
}

export function createGame(name: string, description: string): Game {
  const now = new Date().toISOString();
  const game: Game = { id: uuidv7(), name, description, created_at: now, updated_at: now };
  store([game, ...games()]);
  return game;
}

export function updateGame(id: string, name: string, description: string): void {
  const now = new Date().toISOString();
  store(
    games().map((game) =>
      game.id === id ? { ...game, name, description, updated_at: now } : game,
    ),
  );
}

export function deleteGame(id: string): void {
  store(games().filter((game) => game.id !== id));
}
