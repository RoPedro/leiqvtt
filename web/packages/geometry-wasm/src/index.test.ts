import { readFile } from "node:fs/promises";
import { expect, it } from "vitest";
import { initSync } from "../pkg/leiqvtt_geometry_wasm.js";
import { squareGridLines } from "./index";

// The math is tested in Rust; this checks that the build and the bindings work.
it("computes grid lines in WASM", async () => {
  const wasm = new URL("../pkg/leiqvtt_geometry_wasm_bg.wasm", import.meta.url);
  initSync({ module: await readFile(wasm) });
  expect([...squareGridLines(0.5, 0.5, 1.5, 2.5)]).toEqual([
    1, 0.5, 1, 2.5, 0.5, 1, 1.5, 1, 0.5, 2, 1.5, 2,
  ]);
});
