// Icons for the six abilities, each with its own hover animation (styles.css,
// "Ability icons"; all gated by the motion setting). Strength, Dexterity, Constitution
// and Intelligence start from Tabler icons (MIT, @tabler/icons); Wisdom and Charisma are
// drawn here in the same style.
//
// Not shown on the sheet for now (plain names read better there); kept for later use.

import type { SheetAbility } from "@leiqvtt/client-sdk";
import { Match, Switch } from "solid-js";
import { TablerIcon } from "../layout/icons";

/** Tabler "muscle-bicep": the arm flexes. */
function StrengthIcon() {
  return (
    <g class="ability-icon__flex">
      <path d="M9 15.5c1 -2.3 1.4 -4.8 1 -7.5h1.5a2.5 2.5 0 0 0 0 -5h-2.6a3 3 0 0 0 -2.8 1.9c-1.6 3.9 -3.1 8 -3.1 11.6c0 3 3.5 4.5 8.5 4.5c5.5 0 9.5 -1 9.5 -5c0 -2.7 -1.7 -4.5 -3.7 -4.5c-.8 0 -1.5 .2 -2.1 .7c-2.2 -1.4 -4.7 -.7 -6.2 3.3" />
    </g>
  );
}

/** Tabler "run-sprint": the runner bobs while wind lines stream past, plus a third one. */
function DexterityIcon() {
  return (
    <>
      <g class="ability-icon__runner">
        <path d="M14.007 5a2 2 0 1 0 4 0a2 2 0 0 0 -4 0" />
        <path d="M7 17l5 1l.75 -1.5" />
        <path d="M18 21v-4l-4 -3l1 -6" />
        <path d="M10 12v-3l5 -1l3 3l3 1" />
      </g>
      <path class="ability-icon__wind ability-icon__wind--1" d="M10 5h-4" />
      <path class="ability-icon__wind ability-icon__wind--2" d="M6 10h-4" />
      <path class="ability-icon__wind ability-icon__wind--3" d="M5 14.5h-3" />
    </>
  );
}

/** Tabler "shield": it pumps like a heartbeat. */
function ConstitutionIcon() {
  return (
    <g class="ability-icon__pump">
      <path d="M12 3a12 12 0 0 0 8.5 3a12 12 0 0 1 -8.5 15a12 12 0 0 1 -8.5 -15a12 12 0 0 0 8.5 -3" />
    </g>
  );
}

/** Tabler "brain", a little smaller, with sparks that flash around it. */
function IntelligenceIcon() {
  return (
    <>
      <g transform="translate(12 13) scale(0.82) translate(-12 -12)">
        <path d="M15.5 13a3.5 3.5 0 0 0 -3.5 3.5v1a3.5 3.5 0 0 0 7 0v-1.8" />
        <path d="M8.5 13a3.5 3.5 0 0 1 3.5 3.5v1a3.5 3.5 0 0 1 -7 0v-1.8" />
        <path d="M17.5 16a3.5 3.5 0 0 0 0 -7h-.5" />
        <path d="M19 9.3v-2.8a3.5 3.5 0 0 0 -7 0" />
        <path d="M6.5 16a3.5 3.5 0 0 1 0 -7h.5" />
        <path d="M5 9.3v-2.8a3.5 3.5 0 0 1 7 0v10" />
      </g>
      <path class="ability-icon__spark ability-icon__spark--1" d="M3 3.5l1.6 1.6" />
      <path class="ability-icon__spark ability-icon__spark--2" d="M12 .8v1.4" />
      <path class="ability-icon__spark ability-icon__spark--3" d="M21 3.5l-1.6 1.6" />
      <path class="ability-icon__spark ability-icon__spark--4" d="M1.2 12h1.4" />
      <path class="ability-icon__spark ability-icon__spark--5" d="M22.8 12h-1.4" />
    </>
  );
}

/** A stick figure sitting cross-legged; it floats up, and its shadow shrinks. */
function WisdomIcon() {
  return (
    <>
      <g class="ability-icon__float">
        <circle cx="12" cy="4.5" r="2.5" />
        <path d="M12 7v6.5" />
        <path d="M12 10l-3.5 2.5l-2 -1.5" />
        <path d="M12 10l3.5 2.5l2 -1.5" />
        <path d="M12 13.5l-5 3l9 2.5" />
        <path d="M12 13.5l5 3l-9 2.5" />
      </g>
      <path class="ability-icon__shadow" d="M8 22.5h8" />
    </>
  );
}

/** Tabler "mood-check" without the check (a full face). It winks with a sassy smile. */
function CharismaIcon() {
  return (
    <g class="ability-icon__face">
      <path d="M3 12a9 9 0 1 0 18 0a9 9 0 1 0 -18 0" />
      <path d="M15 10h.01" />
      <g class="ability-icon__calm">
        <path d="M9 10h.01" />
        <path d="M9.5 15c.658 .64 1.56 1 2.5 1s1.842 -.36 2.5 -1" />
      </g>
      <g class="ability-icon__sassy">
        <path d="M8 8.6l2 1.4l-2 1.4" />
        <path d="M8.8 14c.4 1.6 1.6 2.4 3.2 2.4h3.2" />
      </g>
    </g>
  );
}

/** The icon shown left of an ability's name. */
export function AbilityIcon(props: { ability: SheetAbility }) {
  return (
    <span class={["ability-icon", `ability-icon--${props.ability}`]}>
      <TablerIcon class="ability-icon__svg">
        <Switch>
          <Match when={props.ability === "str"}>
            <StrengthIcon />
          </Match>
          <Match when={props.ability === "dex"}>
            <DexterityIcon />
          </Match>
          <Match when={props.ability === "con"}>
            <ConstitutionIcon />
          </Match>
          <Match when={props.ability === "int"}>
            <IntelligenceIcon />
          </Match>
          <Match when={props.ability === "wis"}>
            <WisdomIcon />
          </Match>
          <Match when={props.ability === "cha"}>
            <CharismaIcon />
          </Match>
        </Switch>
      </TablerIcon>
    </span>
  );
}
