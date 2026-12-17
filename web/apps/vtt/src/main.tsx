import { render } from "@solidjs/web";
import { App } from "./App";
import { initMotion } from "./motion";
import { getLocale } from "./paraglide/runtime.js";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("#root element missing from index.html");

document.documentElement.lang = getLocale();
initMotion();
render(() => <App />, root);
