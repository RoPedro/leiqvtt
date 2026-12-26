import { ApiRequestError, type Asset } from "@leiqvtt/client-sdk";
import { createSignal, For, onSettled, Show } from "solid-js";
import { api } from "../api";
import { AssetImage } from "../components/AssetImage";
import { formatFileSize } from "../components/format";
import { Modal } from "../components/Modal";
import { IMAGE_TYPES, imageErrorText, imageSideMax, LIBRARY_IMAGE_SIZE_MAX } from "../images";
import { m } from "../paraglide/messages.js";
import { TrashIcon } from "./icons";

const LIMITS = { megabytes: 50, isGm: true };
/** Large maps over a slow connection take minutes; one that never answers gives up. */
const UPLOAD_TIMEOUT_MS = 600_000;

function errorText(error: unknown): string {
  const text = imageErrorText(error, LIMITS);
  if (text !== undefined) return text;
  if (!(error instanceof ApiRequestError)) return m.import_error_network();
  switch (error.code) {
    case "asset_in_use":
      return m.assets_error_in_use();
    case "forbidden":
      return m.document_error_forbidden();
    default:
      return m.games_error_generic({ code: error.code });
  }
}

const nameOf = (asset: Asset) => asset.name || m.assets_unnamed();

/** The game's image library (docs/TODO.md §9). For the GM until players can upload. */
export function AssetsTab(props: { gameId?: string | undefined }) {
  return (
    <div class="documents">
      <h2 class="sidebar__heading">{m.tab_assets()}</h2>
      <Show when={props.gameId} fallback={<p class="muted">{m.tab_assets_description()}</p>}>
        {(gameId) => <Library gameId={gameId()} />}
      </Show>
    </div>
  );
}

function Library(props: { gameId: string }) {
  const [assets, setAssets] = createSignal<Asset[] | undefined>();
  const [loadFailed, setLoadFailed] = createSignal(false);
  const [query, setQuery] = createSignal("");
  const [sending, setSending] = createSignal<{ index: number; count: number } | undefined>();
  const [problems, setProblems] = createSignal<string[]>([]);
  const [deleting, setDeleting] = createSignal<Asset | undefined>();

  onSettled(() => {
    let current = true;
    api.assets(props.gameId).then(
      // An upload may have finished first: keep what the list doesn't have yet.
      ({ assets: loaded }) =>
        current &&
        setAssets((now) => [
          ...(now ?? []).filter((asset) => !loaded.some((each) => each.id === asset.id)),
          ...loaded,
        ]),
      () => current && setLoadFailed(true),
    );
    return () => {
      current = false;
    };
  });

  const matching = () => {
    const words = query().trim().toLocaleLowerCase();
    return (assets() ?? []).filter((asset) => nameOf(asset).toLocaleLowerCase().includes(words));
  };

  // One at a time: the server handles one large image at a time, too.
  const upload = async (files: File[]) => {
    const failed: string[] = [];
    setProblems([]);
    for (const [index, file] of files.entries()) {
      setSending({ index: index + 1, count: files.length });
      try {
        if (file.size > LIBRARY_IMAGE_SIZE_MAX) {
          failed.push(`${file.name}: ${m.image_error_too_large({ megabytes: LIMITS.megabytes })}`);
          continue;
        }
        const asset = await api.uploadAsset(props.gameId, file, {
          name: file.name,
          signal: AbortSignal.timeout(UPLOAD_TIMEOUT_MS),
        });
        setAssets((now) => [asset, ...(now ?? [])]);
      } catch (e) {
        failed.push(`${file.name}: ${errorText(e)}`);
      }
    }
    setSending(undefined);
    setProblems(failed);
  };

  return (
    <>
      <div class="documents__toolbar">
        <input
          class="documents__search"
          type="search"
          placeholder={m.documents_search()}
          aria-label={m.documents_search()}
          value={query()}
          onInput={(event) => setQuery(event.currentTarget.value)}
        />
        <label class={["btn btn--small btn--primary", { "btn--locked": sending() !== undefined }]}>
          {m.assets_upload()}
          <input
            type="file"
            accept={IMAGE_TYPES}
            multiple
            class="visually-hidden"
            disabled={sending() !== undefined}
            onChange={(event) => {
              const files = [...(event.currentTarget.files ?? [])];
              event.currentTarget.value = "";
              if (files.length > 0) void upload(files);
            }}
          />
        </label>
      </div>
      <p class="field__hint">{m.assets_hint({ pixels: imageSideMax(true) })}</p>
      <Show when={sending()}>
        {(now) => (
          <p class="muted" role="status">
            {m.assets_uploading({ index: now().index, count: now().count })}
          </p>
        )}
      </Show>
      <Show when={problems().length > 0}>
        <div class="form-error" role="alert">
          <For each={problems()}>{(problem) => <p>{problem}</p>}</For>
        </div>
      </Show>
      <Show when={loadFailed()}>
        <p class="form-error">{m.assets_load_error()}</p>
      </Show>
      <Show when={assets() !== undefined && matching().length === 0}>
        <p class="placeholder">{m.documents_empty()}</p>
      </Show>
      <ul class="asset-grid">
        <For each={matching()} keyed={(asset) => asset.id}>
          {(asset) => (
            <li class="asset-card">
              <div class="asset-card__picture">
                <AssetImage assetId={asset().id} alt="" thumbnail />
              </div>
              <span class="asset-card__name" title={nameOf(asset())}>
                {nameOf(asset())}
              </span>
              <span class="asset-card__facts muted">
                {`${asset().width} × ${asset().height} · ${formatFileSize(asset().size_bytes)}`}
              </span>
              <button
                type="button"
                class="icon-button doc-row__delete asset-card__delete"
                aria-label={m.document_delete_named({ title: nameOf(asset()) })}
                title={m.document_delete_named({ title: nameOf(asset()) })}
                onClick={() => setDeleting(asset())}
              >
                <TrashIcon />
              </button>
            </li>
          )}
        </For>
      </ul>
      <Show when={deleting()}>
        {(asset) => (
          <DeleteAssetDialog
            asset={asset()}
            gameId={props.gameId}
            onClose={() => setDeleting(undefined)}
            onDeleted={(id) => setAssets((now) => now?.filter((each) => each.id !== id))}
          />
        )}
      </Show>
    </>
  );
}

function DeleteAssetDialog(props: {
  asset: Asset;
  gameId: string;
  onClose: () => void;
  onDeleted: (id: string) => void;
}) {
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | undefined>();
  const remove = async () => {
    const id = props.asset.id;
    setBusy(true);
    setError(undefined);
    try {
      await api.deleteAsset(props.gameId, id);
      props.onDeleted(id);
      props.onClose();
    } catch (e) {
      setError(errorText(e));
      setBusy(false);
    }
  };
  return (
    <Modal title={m.assets_delete_title()} onClose={props.onClose}>
      <form
        class="form"
        onSubmit={(event) => {
          event.preventDefault();
          if (!busy()) void remove();
        }}
      >
        <p>{m.document_delete_warning({ title: nameOf(props.asset) })}</p>
        <Show when={error()}>
          <p class="form-error" role="alert">
            {error()}
          </p>
        </Show>
        <div class="doc-editor__buttons">
          <button type="button" class="btn btn--ghost" onClick={() => props.onClose()}>
            {m.document_cancel()}
          </button>
          <button type="submit" class="btn btn--danger" disabled={busy()}>
            {m.document_delete_forever()}
          </button>
        </div>
      </form>
    </Modal>
  );
}
