import type { JSX } from "@solidjs/web";
import { navigate } from "../router";

/** An in-app link: navigates without reloading, but keeps normal link behavior (new tab…). */
export function Link(props: { href: string; class?: string; children: JSX.Element }) {
  return (
    <a
      href={props.href}
      class={props.class}
      onClick={(event) => {
        if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey)
          return;
        event.preventDefault();
        navigate(props.href);
      }}
    >
      {props.children}
    </a>
  );
}
