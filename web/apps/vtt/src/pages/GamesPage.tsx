import { ApiRequestError, type DistanceUnit, type RulesEdition } from "@leiqvtt/client-sdk";
import { createSignal, For, Match, Show, Switch } from "solid-js";
import { signOut, user } from "../auth";
import { loadFailed, removeSource, sources } from "../compendium";
import { ContentImport } from "../components/ContentImport";
import { formatDate } from "../components/format";
import { InviteDialog } from "../components/InviteDialog";
import { initialValue } from "../components/initialValue";
import { Link } from "../components/Link";
import { Modal } from "../components/Modal";
import { createGame, deleteGame, type Game, games, gamesLoadFailed, updateGame } from "../games";
import { locale } from "../i18n";
import { m } from "../paraglide/messages.js";
import { navigate } from "../router";

type Dialog =
  | { kind: "create" }
  | { kind: "edit"; game: Game }
  | { kind: "invite"; game: Game }
  | { kind: "import" };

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
        <span class="top-bar__user muted">
          {m.top_signed_in_as({ name: user()?.display_name ?? "" })}
        </span>
        <button
          type="button"
          class="btn btn--ghost"
          onClick={() => {
            void signOut().then(() => navigate("/auth"));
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

          <Show when={gamesLoadFailed()}>
            <p class="form-error" role="alert">
              {m.games_load_error()}
            </p>
          </Show>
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
                      {rulesLabel(game().rules_edition)} ·{" "}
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
                      <button
                        type="button"
                        class="btn btn--ghost"
                        onClick={() => setDialog({ kind: "invite", game: game() })}
                      >
                        {m.games_invite()}
                      </button>
                    </div>
                  </li>
                )}
              </For>
            </ul>
          </Show>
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
            <Match when={open.kind === "invite" ? open.game : undefined} keyed>
              {(game) => <InviteDialog game={game} onClose={close} />}
            </Match>
            <Match when={open.kind === "create" || open.kind === "edit"}>
              <GameForm game={open.kind === "edit" ? open.game : null} onClose={close} />
            </Match>
          </Switch>
        )}
      </Show>
    </div>
  );
}

function rulesLabel(edition: RulesEdition): string {
  return edition === "2024" ? m.games_rules_2024() : m.games_rules_2014();
}

function saveErrorText(error: unknown): string {
  if (!(error instanceof ApiRequestError)) return m.import_error_network();
  switch (error.code) {
    case "campaign_name_required":
      return m.games_error_name_required();
    case "campaign_name_too_long":
      return m.games_error_name_too_long();
    case "campaign_description_too_long":
      return m.games_error_description_too_long();
    case "campaign_not_found":
      return m.game_not_found_title();
    default:
      return m.games_error_generic({ code: error.code });
  }
}

/** Create (game = null) or edit a game. */
function GameForm(props: { game: Game | null; onClose: () => void }) {
  const existing = props.game;
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  const run = async (action: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);
    try {
      await action();
      props.onClose();
    } catch (e) {
      setError(saveErrorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal title={existing ? m.games_dialog_edit() : m.games_new()} onClose={props.onClose}>
      <form
        class="form"
        onSubmit={(event) => {
          event.preventDefault();
          if (busy()) return;
          const data = new FormData(event.currentTarget);
          const request = {
            name: String(data.get("name") ?? "").trim(),
            description: String(data.get("description") ?? "").trim(),
            rules_edition: String(data.get("rules_edition")) as RulesEdition,
            distance_unit: String(data.get("distance_unit")) as DistanceUnit,
          };
          if (!request.name) return;
          void run(() => (existing ? updateGame(existing.id, request) : createGame(request)));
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
            ref={initialValue(existing?.name ?? "")}
            placeholder={m.games_name_placeholder()}
          />
        </label>
        <label class="field">
          <span class="field__label">{m.games_description()}</span>
          <textarea
            name="description"
            rows={3}
            maxlength={500}
            ref={initialValue(existing?.description ?? "")}
          />
        </label>
        <div class="form-row">
          <label class="field">
            <span class="field__label">{m.games_rules()}</span>
            <select name="rules_edition">
              <option value="2014" selected={(existing?.rules_edition ?? "2014") === "2014"}>
                {m.games_rules_2014()}
              </option>
              <option value="2024" selected={existing?.rules_edition === "2024"}>
                {m.games_rules_2024()}
              </option>
            </select>
          </label>
          <label class="field">
            <span class="field__label">{m.games_unit()}</span>
            <select name="distance_unit">
              <option value="feet" selected={(existing?.distance_unit ?? "feet") === "feet"}>
                {m.games_unit_feet()}
              </option>
              <option value="meters" selected={existing?.distance_unit === "meters"}>
                {m.games_unit_meters()}
              </option>
            </select>
          </label>
        </div>
        <p class="field__hint muted">{m.games_settings_hint()}</p>

        <Show when={error()}>
          {(text) => (
            <p class="form-error" role="alert">
              {text()}
            </p>
          )}
        </Show>

        <div class="form-actions">
          <Show when={existing}>
            {(game) => (
              <button
                type="button"
                class="btn btn--danger form-actions__start"
                disabled={busy()}
                onClick={() => {
                  if (!window.confirm(m.games_delete_confirm({ name: game().name }))) return;
                  void run(() => deleteGame(game().id));
                }}
              >
                {m.games_delete()}
              </button>
            )}
          </Show>
          <button type="button" class="btn btn--ghost" onClick={() => props.onClose()}>
            {m.dialog_cancel()}
          </button>
          <button type="submit" class="btn btn--primary" disabled={busy()}>
            {existing ? m.games_save() : m.games_create()}
          </button>
        </div>
      </form>
    </Modal>
  );
}
