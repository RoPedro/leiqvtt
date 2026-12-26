import type { JSX } from "@solidjs/web";

// Small inline icons (no icon font or external requests, to keep the CSP strict).

export function ChevronIcon(props: { direction: "left" | "right" | "up" | "down" }) {
  const rotation = { right: 0, down: 90, left: 180, up: 270 };
  return (
    <svg
      class="icon"
      viewBox="0 0 16 16"
      aria-hidden="true"
      style={{ transform: `rotate(${rotation[props.direction]}deg)` }}
    >
      <path d="M6 3l5 5-5 5" fill="none" stroke="currentColor" stroke-width="1.8" />
    </svg>
  );
}

export function SelectIcon() {
  return (
    <svg class="icon" viewBox="0 0 16 16" aria-hidden="true">
      <path d="M3 2l9 5.5-4 1 2.5 4.5-1.8 1-2.5-4.5L3 12z" fill="currentColor" />
    </svg>
  );
}

export function RulerIcon() {
  return (
    <svg class="icon" viewBox="0 0 16 16" aria-hidden="true">
      <path
        d="M1.5 10.5l9-9 4 4-9 9zM4 8l1.5 1.5M6 6l2 2M8 4l1.5 1.5M10 2l2 2"
        fill="none"
        stroke="currentColor"
        stroke-width="1.3"
      />
    </svg>
  );
}

/** Tabler "icosahedron" (MIT, @tabler/icons). */
export function DiceIcon() {
  return (
    <svg
      class="icon"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d="M21 8.007v7.986a2 2 0 0 1 -1.006 1.735l-7 4.007a2 2 0 0 1 -1.988 0l-7 -4.007a2 2 0 0 1 -1.006 -1.735v-7.986a2 2 0 0 1 1.006 -1.735l7 -4.007a2 2 0 0 1 1.988 0l7 4.007a2 2 0 0 1 1.006 1.735" />
      <path d="M3.29 6.97l4.21 2.03" />
      <path d="M20.71 6.97l-4.21 2.03" />
      <path d="M20.7 17h-17.4" />
      <path d="M11.76 2.03l-4.26 6.97l-4.3 7.84" />
      <path d="M12.24 2.03q 2.797 4.44 4.26 6.97t 4.3 7.84" />
      <path d="M12 17l-4.5 -8h9l-4.5 8" />
      <path d="M12 17v5" />
    </svg>
  );
}

export function GripIcon() {
  return (
    <svg class="icon" viewBox="0 0 16 16" aria-hidden="true">
      <path d="M14 6L6 14M14 10l-4 4" fill="none" stroke="currentColor" stroke-width="1.5" />
    </svg>
  );
}

// Sidebar tab icons from Tabler Icons v3.59.0 (outline), https://tabler.io/icons
// MIT License, Copyright (c) 2020-2024 Paweł Kuna.

export function TablerIcon(props: { children: JSX.Element; class?: string }) {
  return (
    <svg
      class={["icon icon--tabler", props.class]}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      {props.children}
    </svg>
  );
}

/** Tabler "file-invoice": Documents tab. */
export function FileInvoiceIcon() {
  return (
    <TablerIcon>
      <path d="M14 3v4a1 1 0 0 0 1 1h4" />
      <path d="M17 21h-10a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2h7l5 5v11a2 2 0 0 1 -2 2" />
      <path d="M9 7l1 0" />
      <path d="M9 13l6 0" />
      <path d="M13 17l2 0" />
    </TablerIcon>
  );
}

/** Tabler "books": Compendium tab. */
export function BooksIcon() {
  return (
    <TablerIcon>
      <path d="M5 5a1 1 0 0 1 1 -1h2a1 1 0 0 1 1 1v14a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1l0 -14" />
      <path d="M9 5a1 1 0 0 1 1 -1h2a1 1 0 0 1 1 1v14a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1l0 -14" />
      <path d="M5 8h4" />
      <path d="M9 16h4" />
      <path d="M13.803 4.56l2.184 -.53c.562 -.135 1.133 .19 1.282 .732l3.695 13.418a1.02 1.02 0 0 1 -.634 1.219l-.133 .041l-2.184 .53c-.562 .135 -1.133 -.19 -1.282 -.732l-3.695 -13.418a1.02 1.02 0 0 1 .634 -1.219l.133 -.041" />
      <path d="M14 9l4 -1" />
      <path d="M16 16l3.923 -.98" />
    </TablerIcon>
  );
}

/** Tabler "photo": Assets tab. */
export function PhotoIcon() {
  return (
    <TablerIcon>
      <path d="M15 8h.01" />
      <path d="M3 6a3 3 0 0 1 3 -3h12a3 3 0 0 1 3 3v12a3 3 0 0 1 -3 3h-12a3 3 0 0 1 -3 -3v-12" />
      <path d="M3 16l5 -5c.928 -.893 2.072 -.893 3 0l5 5" />
      <path d="M14 14l1 -1c.928 -.893 2.072 -.893 3 0l3 3" />
    </TablerIcon>
  );
}

/** Tabler "clef": Jukebox tab. */
export function ClefIcon() {
  return (
    <TablerIcon>
      <path d="M16 12a4.16 4.16 0 0 1 -5.62 3.89a3.78 3.78 0 0 1 -2.38 -3.39a3.42 3.42 0 0 1 2.34 -3.38l3.79 -1.42a2.89 2.89 0 0 0 1.87 -2.7a2 2 0 1 0 -4 0v14a2 2 0 1 1 -4 0" />
    </TablerIcon>
  );
}

/** Tabler "settings": Settings tab. */
export function SettingsIcon() {
  return (
    <TablerIcon>
      <path d="M10.325 4.317c.426 -1.756 2.924 -1.756 3.35 0a1.724 1.724 0 0 0 2.573 1.066c1.543 -.94 3.31 .826 2.37 2.37a1.724 1.724 0 0 0 1.065 2.572c1.756 .426 1.756 2.924 0 3.35a1.724 1.724 0 0 0 -1.066 2.573c.94 1.543 -.826 3.31 -2.37 2.37a1.724 1.724 0 0 0 -2.572 1.065c-.426 1.756 -2.924 1.756 -3.35 0a1.724 1.724 0 0 0 -2.573 -1.066c-1.543 .94 -3.31 -.826 -2.37 -2.37a1.724 1.724 0 0 0 -1.065 -2.572c-1.756 -.426 -1.756 -2.924 0 -3.35a1.724 1.724 0 0 0 1.066 -2.573c-.94 -1.543 .826 -3.31 2.37 -2.37c1 .608 2.296 .07 2.572 -1.065" />
      <path d="M9 12a3 3 0 1 0 6 0a3 3 0 0 0 -6 0" />
    </TablerIcon>
  );
}

/** Tabler "trash". The lid is its own group so it can open on hover (styles.css). */
export function TrashIcon() {
  return (
    <TablerIcon>
      <g class="trash-icon__lid">
        <path d="M4 7l16 0" />
        <path d="M9 7v-3a1 1 0 0 1 1 -1h4a1 1 0 0 1 1 1v3" />
      </g>
      <path d="M10 11l0 6" />
      <path d="M14 11l0 6" />
      <path d="M5 7l1 12a2 2 0 0 0 2 2h8a2 2 0 0 0 2 -2l1 -12" />
    </TablerIcon>
  );
}

let archiveClips = 0;

/**
 * Tabler "archive" (moved down 2px) with a sheet of paper above it. `in`: the paper
 * sinks into the box on hover. `out`: it starts half inside and is pulled out and gone
 * on hover. A clip hides the part of the paper inside the box (styles.css animates it).
 */
export function ArchiveIcon(props: { direction: "in" | "out" }) {
  const clip = `archive-clip-${++archiveClips}`;
  return (
    <TablerIcon>
      <defs>
        <clipPath id={clip}>
          <rect x="0" y="0" width="24" height="7" />
        </clipPath>
      </defs>
      <g clip-path={`url(#${clip})`}>
        <g class={["archive-icon__paper", `archive-icon__paper--${props.direction}`]}>
          <path d="M8 8v-6h8v6" />
          <path d="M10 5h4" />
        </g>
      </g>
      <path d="M3 8a2 2 0 0 1 2 -2h14a2 2 0 0 1 2 2a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2" />
      <path d="M5 10v10a2 2 0 0 0 2 2h10a2 2 0 0 0 2 -2v-10" />
      <path d="M10 14l4 0" />
    </TablerIcon>
  );
}

/** Tabler "sword": the sheet's Attacks tab. */
export function SwordIcon() {
  return (
    <TablerIcon>
      <path d="M20 4v5l-9 7l-4 4l-3 -3l4 -4l7 -9l5 0" />
      <path d="M6.5 11.5l6 6" />
    </TablerIcon>
  );
}

/** Crossed tools (drawn for leiqvtt): the sheet's Class features tab. */
export function ClassIcon() {
  return (
    <svg
      class="icon icon--tabler"
      viewBox="0 0 32 32"
      fill="none"
      stroke="currentColor"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <g stroke-width="2">
        <path
          transform="translate(4 4)"
          d="M24 0L24 6.667L9.333 18.667L4 24L0 20L5.333 14.667L17.333 0L24 0Z"
        />
        <path d="M6.667 17.333l8 8" />
        <circle cx="7.333" cy="7.333" r="4" />
      </g>
      <g stroke-width="1">
        <path d="M8.493 11.16l3.84 3.84" />
        <path d="M11.16 8.493l3.573 3.573" />
        <path
          transform="translate(17 17.267)"
          d="M0 2.4L7 9.4C7.736 10.136 8.93 10.136 9.667 9.4C10.403 8.664 10.403 7.47 9.667 6.733L2.933 0"
        />
      </g>
    </svg>
  );
}

/** A long-eared face (drawn for leiqvtt): the sheet's Race features tab. */
export function RaceIcon() {
  return (
    <svg
      class="icon icon--tabler icon--race"
      viewBox="0 0 48 48"
      fill="none"
      stroke="currentColor"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <g stroke-width="1">
        <path transform="translate(7 3)" d="M0 11L3 6L10 0L17 4L24 0L31 6L34 11" />
        <path transform="translate(7 25)" d="M0 0L1 10L7 19L27 19L33 10L34 0" />
      </g>
      <g stroke-width="1.5">
        <path transform="translate(4 10)" d="M7.6 10L0 0L3 15L8 16" />
        <path transform="translate(36 10)" d="M0.4 10L8 0L5 15L0 16" />
        <path
          transform="translate(11.6 13)"
          d="M12.4 3L1.4 0L0 7L0.4 13L12.4 20.8L24.4 13L24.8 7L23.4 0L12.4 3Z"
        />
      </g>
    </svg>
  );
}

/** A staff (drawn for leiqvtt, filled): the sheet's Spells tab. */
export function StaffIcon() {
  return (
    <svg class="icon icon--tabler" viewBox="6 6 88 88" fill="currentColor" aria-hidden="true">
      <path d="M 24.117188,9.5917969 9.2167969,30.804688 31.1875,45.326172 l 8.712891,-1.136719 5.55664,-5.177734 0.50586,-3.914063 -20.960938,-6.566406 5.175781,-7.576172 12.501954,3.15625 -0.126954,-9.216797 z m 22.728515,31.0625001 -5.681641,5.175781 43.814454,43.4375 5.050781,-5.177734 z" />
    </svg>
  );
}

/** Tabler "edit": the sheet's edit mode. */
export function EditIcon() {
  return (
    <TablerIcon>
      <path d="M7 7h-1a2 2 0 0 0 -2 2v9a2 2 0 0 0 2 2h9a2 2 0 0 0 2 -2v-1" />
      <path d="M20.385 6.585a2.1 2.1 0 0 0 -2.97 -2.97l-8.415 8.385v3h3l8.385 -8.415" />
      <path d="M16 5l3 3" />
    </TablerIcon>
  );
}

/** Tabler "message-circle": show a sheet feature in the chat. */
export function MessageCircleIcon() {
  return (
    <TablerIcon>
      <path d="M3 20l1.3 -3.9c-2.324 -3.437 -1.426 -7.872 2.1 -10.374c3.526 -2.501 8.59 -2.296 11.845 .48c3.255 2.777 3.695 7.266 1.029 10.501c-2.666 3.235 -7.615 4.215 -11.574 2.293l-4.7 1" />
    </TablerIcon>
  );
}

/** Tabler "map-2": the scenes of the game. */
export function ScenesIcon() {
  return (
    <TablerIcon>
      <path d="M12 18.5l-3 -1.5l-6 3v-13l6 -3l6 3l6 -3v7.5" />
      <path d="M9 4v13" />
      <path d="M15 7v5.5" />
      <path d="M21.121 20.121a3 3 0 1 0 -4.242 0c.418 .419 1.125 1.045 2.121 1.879c1.051 -.89 1.759 -1.516 2.121 -1.879z" />
      <path d="M19 18v.01" />
    </TablerIcon>
  );
}

export function MinusIcon() {
  return (
    <TablerIcon>
      <path d="M5 12h14" />
    </TablerIcon>
  );
}

export function PlusIcon() {
  return (
    <TablerIcon>
      <path d="M12 5v14" />
      <path d="M5 12h14" />
    </TablerIcon>
  );
}

/** Tabler "maximize": show the whole map. */
export function FitIcon() {
  return (
    <TablerIcon>
      <path d="M4 8v-2a2 2 0 0 1 2 -2h2" />
      <path d="M4 16v2a2 2 0 0 0 2 2h2" />
      <path d="M16 4h2a2 2 0 0 1 2 2v2" />
      <path d="M16 20h2a2 2 0 0 0 2 -2v-2" />
    </TablerIcon>
  );
}
