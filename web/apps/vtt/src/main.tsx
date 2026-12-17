import { render } from "@solidjs/web";
import { App } from "./App";
import { loadSources } from "./compendium";
import { initMotion } from "./motion";
import { getLocale } from "./paraglide/runtime.js";
import { initRouter } from "./router";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("#root element missing from index.html");

document.documentElement.lang = getLocale();
initMotion();
// The router's first redirect depends on whether content exists; if the server is
// unreachable this resolves anyway (no content) and the pages show the server status.
void loadSources().finally(() => {
  initRouter();
  render(() => <App />, root);
});
