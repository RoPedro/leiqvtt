import { ContentImport } from "../components/ContentImport";
import { Link } from "../components/Link";
import { m } from "../paraglide/messages.js";
import { navigate } from "../router";

/** `/first-steps`: shown after sign-in while no content has been imported. */
export function FirstStepsPage() {
  return (
    <main class="center-page">
      <div class="center-page__card first-steps">
        <header>
          <p class="eyebrow">{m.first_steps_title()}</p>
          <h1 class="page-title">{m.import_title()}</h1>
          <p class="muted">{m.first_steps_intro()}</p>
        </header>

        <ContentImport onImported={() => navigate("/games")} />

        <Link href="/games" class="link-button first-steps__skip">
          {m.first_steps_skip()}
        </Link>
      </div>
    </main>
  );
}
