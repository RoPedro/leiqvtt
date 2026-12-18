import type { ChatEntry } from "@leiqvtt/client-sdk";
import { ApiRequestError } from "@leiqvtt/client-sdk";
import { createEffect, createSignal, For, Match, Show, Switch } from "solid-js";
import { useGameChat } from "../chat";
import { formatTime } from "../components/format";
import { m } from "../paraglide/messages.js";
import { RollBreakdown, rollFormula, visibilityLabel } from "./RollBreakdown";

const TEXT_MAX = 2000;

/** The chat of a game: messages and rolls, newest at the bottom. */
export function ChatPanel(props: { gameId: string }) {
  const chat = useGameChat(props.gameId);
  const [draft, setDraft] = createSignal("");
  const [error, setError] = createSignal<string | undefined>();
  let log!: HTMLDivElement;

  // Follow new entries, unless the reader scrolled up to read older ones.
  let stick = true;
  createEffect(
    () => chat.entries().length,
    () => {
      if (stick) log.scrollTop = log.scrollHeight;
    },
  );

  const send = async () => {
    const text = draft().trim();
    if (!text) return;
    setError(undefined);
    try {
      await chat.send(text);
      setDraft("");
    } catch (e) {
      setError(
        e instanceof ApiRequestError && e.code === "chat_text_invalid"
          ? m.chat_error_too_long()
          : m.chat_error_send(),
      );
    }
  };

  return (
    <div class="chat">
      <div
        class="chat__log"
        ref={log}
        role="log"
        aria-live="polite"
        onScroll={() => {
          stick = log.scrollHeight - log.scrollTop - log.clientHeight < 24;
        }}
      >
        <Show when={chat.loadFailed()}>
          <p class="form-error">{m.chat_error_load()}</p>
        </Show>
        <Show
          when={chat.entries().length > 0}
          fallback={<p class="placeholder">{m.chat_empty()}</p>}
        >
          <For each={chat.entries()} keyed={(entry) => entry.id}>
            {(entry) => <ChatLine entry={entry()} />}
          </For>
        </Show>
      </div>
      <Show when={chat.status() === "connecting"}>
        <p class="chat__status">{m.chat_reconnecting()}</p>
      </Show>
      <Show when={error()}>
        <p class="chat__status chat__status--error" role="alert">
          {error()}
        </p>
      </Show>
      <form
        class="chat__form"
        onSubmit={(event) => {
          event.preventDefault();
          void send();
        }}
      >
        <input
          class="chat__input"
          type="text"
          maxlength={TEXT_MAX}
          placeholder={m.chat_input_placeholder()}
          aria-label={m.chat_input_placeholder()}
          value={draft()}
          onInput={(event) => setDraft(event.currentTarget.value)}
        />
        <button type="submit" class="chat__send" disabled={draft().trim() === ""}>
          {m.chat_send()}
        </button>
      </form>
    </div>
  );
}

function ChatLine(props: { entry: ChatEntry }) {
  const author = () => props.entry.author;
  return (
    <article class={["chat-line", { "chat-line--gm": author().role === "admin" }]}>
      <header class="chat-line__meta">
        <span class="chat-line__author">{author().display_name}</span>
        <time class="chat-line__time" datetime={props.entry.created_at}>
          {formatTime(props.entry.created_at)}
        </time>
      </header>
      <Switch>
        <Match when={props.entry.body.type === "message" ? props.entry.body.data : undefined}>
          {(message) => <p class="chat-line__text">{message().text}</p>}
        </Match>
        <Match when={props.entry.body.type === "roll" ? props.entry.body.data.roll : undefined}>
          {(roll) => (
            <div class="chat-line__roll">
              <p class="chat-line__rolled">
                {m.chat_rolled({
                  name: author().display_name,
                  formula: rollFormula(roll().count, roll().sides, roll().modifier),
                })}
                <Show when={roll().visibility !== "public"}>
                  <span class="chat-line__badge">{visibilityLabel(roll().visibility)}</span>
                </Show>
              </p>
              <RollBreakdown roll={roll()} compact />
            </div>
          )}
        </Match>
      </Switch>
    </article>
  );
}
