import { render } from "@solidjs/web";
import { App } from "./App";
import { initAuth } from "./auth";
import { installAutoscroll, needsAutoscroll } from "./autoscroll";
import { initMotion } from "./motion";
import { getLocale } from "./paraglide/runtime.js";
import { initRouter } from "./router";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("#root element missing from index.html");

document.documentElement.lang = getLocale();
initMotion();
if (needsAutoscroll(navigator.userAgent)) installAutoscroll();
// The router's first redirect depends on who is signed in (and, for the admin, whether
// content exists); if the server is unreachable this resolves anyway and pages say so.
void initAuth().finally(() => {
  initRouter();
  render(() => <App />, root);
});
