import { ApiRequestError, type ImportJob } from "@leiqvtt/client-sdk";
import { createSignal, Match, Show, Switch } from "solid-js";
import { api } from "../api";
import { loadSources } from "../compendium";
import { locale } from "../i18n";
import { m } from "../paraglide/messages.js";
import { formatFileSize } from "./format";

type Phase =
  | { kind: "idle" }
  | { kind: "uploading"; sent: number; total: number }
  | { kind: "importing"; job: ImportJob | null }
  | { kind: "done"; job: ImportJob }
  | { kind: "failed"; code: string };

/** Message for an error code from the API (or our own "network"). */
function errorText(code: string): string {
  switch (code) {
    case "invalid_zip":
      return m.import_error_invalid_zip();
    case "not_5etools":
      return m.import_error_not_5etools();
    case "upload_too_large":
      return m.import_error_too_large();
    case "import_in_progress":
      return m.import_error_busy();
    case "network":
      return m.import_error_network();
    default:
      return m.import_error_generic({ code });
  }
}

function errorCode(error: unknown): string {
  return error instanceof ApiRequestError ? error.code : "network";
}

/**
 * Picks a ZIP of the 5etools data folder, uploads it in chunks and imports it on the
 * server (docs/TODO.md §1, Import pipeline), showing progress until it's done.
 */
export function ContentImport(props: { onImported?: () => void }) {
  const [file, setFile] = createSignal<File | null>(null);
  const [wrongType, setWrongType] = createSignal(false);
  const [phase, setPhase] = createSignal<Phase>({ kind: "idle" });
  let abort: AbortController | null = null;

  const busy = () => phase().kind === "uploading" || phase().kind === "importing";
  const number = (n: number) => new Intl.NumberFormat(locale()).format(n);
  const percent = (part: number, total: number) =>
    new Intl.NumberFormat(locale(), { style: "percent" }).format(total > 0 ? part / total : 0);

  const pick = (picked: File | undefined) => {
    const isZip = picked?.name.toLowerCase().endsWith(".zip") ?? false;
    setWrongType(picked !== undefined && !isZip);
    setFile(isZip && picked ? picked : null);
    setPhase({ kind: "idle" });
  };

  const run = async (chosen: File) => {
    abort = new AbortController();
    setPhase({ kind: "uploading", sent: 0, total: chosen.size });
    try {
      const upload = await api.uploadFile(chosen, {
        signal: abort.signal,
        onProgress: (sent, total) => setPhase({ kind: "uploading", sent, total }),
      });
      abort = null;
      setPhase({ kind: "importing", job: null });
      const started = await api.startImport(upload.upload_id);
      const job = await api.waitForImport(started.job_id, (update) =>
        setPhase({ kind: "importing", job: update }),
      );
      if (job.state === "failed") {
        setPhase({ kind: "failed", code: job.error?.code ?? "internal" });
        return;
      }
      await loadSources();
      setPhase({ kind: "done", job });
    } catch (error) {
      if (abort?.signal.aborted) setPhase({ kind: "idle" });
      else setPhase({ kind: "failed", code: errorCode(error) });
    } finally {
      abort = null;
    }
  };

  /** Re-imports skip sources that didn't change, so "0 imported" can mean "up to date". */
  const doneText = (job: ImportJob) => {
    if (job.sources_unchanged === 0) {
      return m.import_done({ entries: number(job.entries_stored) });
    }
    if (job.sources_unchanged >= job.sources_done) return m.import_done_up_to_date();
    return m.import_done_partly({
      entries: number(job.entries_stored),
      unchanged: number(job.sources_unchanged),
    });
  };

  const importText = (job: ImportJob | null) => {
    if (!job || job.state === "reading") return m.import_reading();
    return m.import_storing({
      current: job.current_source ?? "…",
      done: number(job.sources_done),
      total: number(job.sources_total),
    });
  };

  return (
    <form
      class="import"
      onSubmit={(event) => {
        event.preventDefault();
        const chosen = file();
        if (chosen && !busy()) void run(chosen);
      }}
    >
      <p class="import__description">{m.import_description()}</p>

      <label class={{ import__picker: true, "import__picker--disabled": busy() }}>
        <input
          class="visually-hidden"
          type="file"
          accept=".zip,application/zip"
          disabled={busy()}
          onChange={(event) => pick(event.currentTarget.files?.[0])}
        />
        <span class="btn">{m.import_choose()}</span>
        <span class="import__file">
          <Show when={file()} fallback={m.import_no_file()}>
            {(chosen) => `${chosen().name} · ${formatFileSize(chosen().size)}`}
          </Show>
        </span>
      </label>

      <Show when={wrongType()}>
        <p class="form-error" role="alert">
          {m.import_wrong_type()}
        </p>
      </Show>

      <div class="import__status" aria-live="polite">
        <Switch>
          <Match
            when={
              phase().kind === "uploading" && (phase() as Extract<Phase, { kind: "uploading" }>)
            }
          >
            {(p) => (
              <>
                <progress class="import__progress" max={p().total} value={p().sent} />
                <span>{m.import_uploading({ percent: percent(p().sent, p().total) })}</span>
              </>
            )}
          </Match>
          <Match
            when={
              phase().kind === "importing" && (phase() as Extract<Phase, { kind: "importing" }>)
            }
          >
            {(p) => (
              <>
                <progress
                  class="import__progress"
                  max={Math.max(p().job?.sources_total ?? 0, 1)}
                  value={p().job?.state === "storing" ? (p().job?.sources_done ?? 0) : undefined}
                />
                <span>{importText(p().job)}</span>
              </>
            )}
          </Match>
          <Match when={phase().kind === "done" && (phase() as Extract<Phase, { kind: "done" }>)}>
            {(p) => (
              <>
                <span class="import__done">{doneText(p().job)}</span>
                <Show when={p().job.warnings > 0}>
                  <span class="muted">
                    {m.import_warnings({ count: number(p().job.warnings) })}
                  </span>
                </Show>
              </>
            )}
          </Match>
          <Match
            when={phase().kind === "failed" && (phase() as Extract<Phase, { kind: "failed" }>)}
          >
            {(p) => (
              <p class="form-error" role="alert">
                {errorText(p().code)}
              </p>
            )}
          </Match>
        </Switch>
      </div>

      <div class="form-actions">
        <Switch>
          <Match when={phase().kind === "uploading"}>
            <button type="button" class="btn btn--ghost" onClick={() => abort?.abort()}>
              {m.dialog_cancel()}
            </button>
          </Match>
          <Match when={phase().kind === "done"}>
            <button type="button" class="btn btn--primary" onClick={() => props.onImported?.()}>
              {m.import_continue()}
            </button>
          </Match>
          <Match when={!busy()}>
            <button type="submit" class="btn btn--primary" disabled={file() === null}>
              {phase().kind === "failed" ? m.import_try_again() : m.import_submit()}
            </button>
          </Match>
        </Switch>
      </div>
    </form>
  );
}
