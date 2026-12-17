import { createSignal, For, Match, Show, Switch } from "solid-js";
import { loadFailed, removeSource, sources } from "../compendium";
import { ContentImport } from "../components/ContentImport";
import { formatDate } from "../components/format";
import { Link } from "../components/Link";
import { Modal } from "../components/Modal";
import { locale } from "../i18n";
import { signOut, user } from "../mock/auth";
import { createGame, deleteGame, type Game, games, updateGame } from "../mock/games";
import { m } from "../paraglide/messages.js";
import { navigate } from "../router";

type Dialog = { kind: "create" } | { kind: "edit"; game: Game } | { kind: "import" };

/** `/games`: the GM's games (create, edit, open) and the imported content. */
export function GamesPage() {
  const [dialog, setDialog] = createSignal<Dialog | null>(null);
  const close = () => setDialog(null);

  return (
    <div class="app-page">
      <header class="top-bar">
        <span class="top-bar__brand">
          <img src="/favicon.svg" alt="" width="28" height="28" />
          LeiqVTT
        </span>
        <span class="top-bar__user muted">{m.top_signed_in_as({ name: user() ?? "" })}</span>
        <button
          type="button"
          class="btn btn--ghost"
          onClick={() => {
            signOut();
            navigate("/auth");
          }}
        >
          {m.top_sign_out()}
        </button>
      </header>

      <main class="app-page__main">
        <section class="section" aria-labelledby="games-heading">
          <div class="section__header">
            <h1 id="games-heading" class="page-title">
              {m.games_title()}
            </h1>
            <button
              type="button"
              class="btn btn--primary"
              onClick={() => setDialog({ kind: "create" })}
            >
              {m.games_new()}
            </button>
          </div>

          <Show when={games().length > 0} fallback={<p class="empty-state">{m.games_empty()}</p>}>
            <ul class="game-grid">
              <For each={games()} keyed={(game) => game.id}>
                {(game) => (
                  <li class="game-card">
                    <h2 class="game-card__name">{game().name}</h2>
                    <Show when={game().description}>
                      <p class="game-card__description">{game().description}</p>
                    </Show>
                    <p class="game-card__meta">
                      {m.games_created({ date: formatDate(game().created_at) })}
                    </p>
                    <div class="game-card__actions">
                      <Link href={`/vtt/${game().id}`} class="btn btn--primary">
                        {m.games_open()}
                      </Link>
                      <button
                        type="button"
                        class="btn btn--ghost"
                        onClick={() => setDialog({ kind: "edit", game: game() })}
                      >
                        {m.games_edit()}
                      </button>
                    </div>
                  </li>
                )}
              </For>
            </ul>
          </Show>
          <p class="mock-note">{m.games_mock_note()}</p>
        </section>

        <section class="section" aria-labelledby="content-heading">
          <div class="section__header">
            <h2 id="content-heading" class="section__title">
              {m.content_title()}
            </h2>
            <button type="button" class="btn" onClick={() => setDialog({ kind: "import" })}>
              {m.import_title()}
            </button>
          </div>

          <Show when={loadFailed()}>
            <p class="form-error" role="alert">
              {m.content_load_error()}
            </p>
          </Show>
          <Show
            when={sources().length > 0}
            fallback={<p class="empty-state">{m.content_empty()}</p>}
          >
            <ul class="source-list">
              <For each={sources()} keyed={(source) => source.id}>
                {(source) => (
                  <li class="source-list__item">
                    <span class="source-list__name">
                      {source().name} <span class="muted">({source().id})</span>
                    </span>
                    <span class="muted">
                      {m.content_entries({
                        count: new Intl.NumberFormat(locale()).format(source().entries),
                      })}{" "}
                      · {m.content_imported_on({ date: formatDate(source().imported_at) })}
                    </span>
                    <button
                      type="button"
                      class="link-button"
                      onClick={() => {
                        if (window.confirm(m.content_remove_confirm({ name: source().name }))) {
                          void removeSource(source().id).catch(() => undefined);
                        }
                      }}
                    >
                      {m.content_remove()}
                    </button>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </section>
      </main>

      <Show when={dialog()} keyed>
        {(open) => (
          <Switch>
            <Match when={open.kind === "import"}>
              <Modal title={m.import_title()} onClose={close}>
                <ContentImport onImported={close} />
              </Modal>
            </Match>
            <Match when={open.kind !== "import"}>
              <GameForm game={open.kind === "edit" ? open.game : null} onClose={close} />
            </Match>
          </Switch>
        )}
      </Show>
    </div>
  );
}

/** Create (game = null) or edit a game. */
function GameForm(props: { game: Game | null; onClose: () => void }) {
  const existing = props.game;
  return (
    <Modal title={existing ? m.games_dialog_edit() : m.games_new()} onClose={props.onClose}>
      <form
        class="form"
        onSubmit={(event) => {
          event.preventDefault();
          const data = new FormData(event.currentTarget);
          const name = String(data.get("name") ?? "").trim();
          const description = String(data.get("description") ?? "").trim();
          if (!name) return;
          if (existing) updateGame(existing.id, name, description);
          else createGame(name, description);
          props.onClose();
        }}
      >
        <label class="field">
          <span class="field__label">{m.games_name()}</span>
          <input
            name="name"
            type="text"
            required
            maxlength={80}
            autofocus
            value={existing?.name ?? ""}
            placeholder={m.games_name_placeholder()}
          />
        </label>
        <label class="field">
          <span class="field__label">{m.games_description()}</span>
          <textarea
            name="description"
            rows={3}
            maxlength={500}
            value={existing?.description ?? ""}
          />
        </label>

        <div class="form-actions">
          <Show when={existing}>
            {(game) => (
              <button
                type="button"
                class="btn btn--danger form-actions__start"
                onClick={() => {
                  if (!window.confirm(m.games_delete_confirm({ name: game().name }))) return;
                  deleteGame(game().id);
                  props.onClose();
                }}
              >
                {m.games_delete()}
              </button>
            )}
          </Show>
          <button type="button" class="btn btn--ghost" onClick={() => props.onClose()}>
            {m.dialog_cancel()}
          </button>
          <button type="submit" class="btn btn--primary">
            {existing ? m.games_save() : m.games_create()}
          </button>
        </div>
      </form>
    </Modal>
  );
}
