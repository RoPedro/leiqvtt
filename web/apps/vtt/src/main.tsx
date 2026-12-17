import { render } from "@solidjs/web";
import { App } from "./App";
import { loadSources } from "./compendium";
import { loadGames } from "./games";
import { initMotion } from "./motion";
import { getLocale } from "./paraglide/runtime.js";
import { initRouter } from "./router";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("#root element missing from index.html");

document.documentElement.lang = getLocale();
initMotion();
// The router's first redirect depends on whether content exists, and game pages need the
// game list; if the server is unreachable these resolve anyway and the pages say so.
void Promise.all([loadSources(), loadGames()]).finally(() => {
  initRouter();
  render(() => <App />, root);
});
