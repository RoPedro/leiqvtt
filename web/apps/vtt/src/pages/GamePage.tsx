import { onSettled, Show } from "solid-js";
import { Link } from "../components/Link";
import { findGame } from "../games";
import { Shell } from "../layout/Shell";
import { m } from "../paraglide/messages.js";

/** `/vtt/{game_id}`: the in-game screen for one game. */
export function GamePage(props: { gameId: string }) {
  const game = () => findGame(props.gameId);

  onSettled(() => {
    const name = findGame(props.gameId)?.name;
    document.title = name ? `${name} · LeiqVTT` : "LeiqVTT";
    return () => {
      document.title = "LeiqVTT";
    };
  });

  return (
    <Show
      when={game()}
      fallback={<NotFound title={m.game_not_found_title()} text={m.game_not_found_text()} />}
    >
      <Shell gameId={props.gameId} />
    </Show>
  );
}

export function NotFound(props: { title: string; text?: string }) {
  return (
    <main class="center-page">
      <div class="center-page__card">
        <h1 class="page-title">{props.title}</h1>
        <Show when={props.text}>
          <p class="muted">{props.text}</p>
        </Show>
        <Link href="/games" class="btn btn--primary">
          {m.back_to_games()}
        </Link>
      </div>
    </main>
  );
}
