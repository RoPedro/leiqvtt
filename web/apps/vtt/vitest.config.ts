import { defineConfig, mergeConfig } from "vitest/config";
import viteConfig from "./vite.config.ts";

// Component tests run in jsdom with the app's own Vite plugins (Solid, Paraglide).
export default mergeConfig(
  viteConfig,
  defineConfig({
    resolve: { conditions: ["browser", "development"] },
    test: {
      environment: "jsdom",
      include: ["src/**/*.test.{ts,tsx}"],
      setupFiles: ["src/test-setup.ts"],
    },
  }),
);
