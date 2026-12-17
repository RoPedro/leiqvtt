import { ApiClient } from "@leiqvtt/client-sdk";

/** The app's API client (same origin; Vite proxies /api in development). */
export const api = new ApiClient();
