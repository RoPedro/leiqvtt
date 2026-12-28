// `crates/geometry` in the browser. `pkg/` is generated: run `just wasm`.

import init from "../pkg/leiqvtt_geometry_wasm.js";

export { resizeRect, snapRect, squareGridLines } from "../pkg/leiqvtt_geometry_wasm.js";

let loading: Promise<unknown> | undefined;

/** Loads the module. Nothing else here works before this resolves. */
export async function loadGeometry(): Promise<void> {
  loading ??= init({
    module_or_path: new URL("../pkg/leiqvtt_geometry_wasm_bg.wasm", import.meta.url),
  });
  try {
    await loading;
  } catch (error) {
    loading = undefined; // so that the next call tries again
    throw error;
  }
}
