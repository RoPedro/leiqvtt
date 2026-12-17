import { paraglideVitePlugin } from "@inlang/paraglide-js";
import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

// The Rust server (`just dev` runs it on 7354). Override with LEIQVTT_API_URL.
const api = process.env.LEIQVTT_API_URL ?? "http://127.0.0.1:7354";

export default defineConfig({
  plugins: [
    solid(),
    paraglideVitePlugin({
      project: "./project.inlang",
      outdir: "./src/paraglide",
      // A saved choice wins; otherwise pt-BR. Never the browser language (ARCHITECTURE.md §10.6).
      strategy: ["localStorage", "baseLocale"],
      emitTsDeclarations: true,
    }),
  ],
  server: {
    port: 7355,
    strictPort: true,
    proxy: {
      "/api": { target: api, ws: true, changeOrigin: false },
    },
  },
  build: {
    target: "es2022",
  },
});
