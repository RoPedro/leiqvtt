// Games (campaigns on the server: /api/v1/campaigns).

import type { Campaign, CreateCampaignRequest, UpdateCampaignRequest } from "@leiqvtt/client-sdk";
import { createSignal } from "solid-js";
import { api } from "./api";

export type Game = Campaign;

const [games, setGames] = createSignal<Game[]>([]);
const [gamesLoadFailed, setGamesLoadFailed] = createSignal(false);

export { games, gamesLoadFailed };

export function findGame(id: string): Game | undefined {
  return games().find((game) => game.id === id);
}

/** Reloads the list. On failure the old list stays and `gamesLoadFailed()` turns true. */
export async function loadGames(): Promise<void> {
  try {
    setGames((await api.campaigns()).campaigns);
    setGamesLoadFailed(false);
  } catch {
    setGamesLoadFailed(true);
  }
}

export async function createGame(request: CreateCampaignRequest): Promise<Game> {
  const game = await api.createCampaign(request);
  setGames([game, ...games()]);
  return game;
}

export async function updateGame(id: string, request: UpdateCampaignRequest): Promise<Game> {
  const game = await api.updateCampaign(id, request);
  setGames(games().map((existing) => (existing.id === id ? game : existing)));
  return game;
}

export async function deleteGame(id: string): Promise<void> {
  await api.deleteCampaign(id);
  setGames(games().filter((game) => game.id !== id));
}

/** A game changed elsewhere (live `campaign_changed`). */
export function applyCampaign(game: Game): void {
  setGames(games().map((existing) => (existing.id === game.id ? game : existing)));
}
