import type { Asset } from "@leiqvtt/client-sdk";
import { createSignal, For, onSettled, Show } from "solid-js";
import { api } from "../api";
import { formatFileSize } from "../components/format";
import { Modal } from "../components/Modal";
import {
  LIBRARY_IMAGE_SIZE_MAX,
  LIBRARY_LIMITS,
  LIBRARY_UPLOAD_TIMEOUT_MS,
  libraryErrorText,
  libraryUploaded,
} from "../images";
import { dragKind, droppedSource } from "../mapDrag";
import { m } from "../paraglide/messages.js";
import { editScene, placeImage, setSceneProblem, viewedScene } from "../scenes";
import type { Role } from "../session";
import { tabletop } from "../tabletop";

/** Files dropped on the map, waiting for a yes. */
interface Dropped {
  files: File[];
  sceneId: string;
  x: number;
  y: number;
  /** Dropped with Alt+Shift: off the grid, as when dragging on the map. */
  free: boolean;
}

/**
 * Receives what is dropped on the map (docs/TODO.md §9): images of the library and of
 * documents are placed at once, files from the computer after asking. `host` is the element
 * that takes the drops.
 */
export function MapDrop(props: { role: Role; gameId: string; host: () => HTMLElement }) {
  const [dropped, setDropped] = createSignal<Dropped | undefined>();
  const isGm = () => props.role === "gm";

  const over = (event: DragEvent) => {
    if (!dragKind(event) || !viewedScene() || !event.dataTransfer) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
  };

  const drop = (event: DragEvent) => {
    const kind = dragKind(event);
    const at = tabletop()?.worldAt(event.clientX, event.clientY);
    const sceneId = viewedScene()?.scene.id;
    if (!kind || !at || sceneId === undefined) return;
    event.preventDefault();
    if (!isGm()) {
      setSceneProblem(m.map_drop_gm_only());
      return;
    }
    const place = { x: at.x, y: at.y, free: event.altKey && event.shiftKey };
    if (kind === "ours") {
      const source = droppedSource(event);
      if (source) void editScene(() => placeImage(props.gameId, sceneId, { source, ...place }));
      return;
    }
    const files = [...(event.dataTransfer?.files ?? [])];
    if (files.length > 0) setDropped({ files, sceneId, ...place });
  };

  /** A file dropped beside the map would replace the whole page with it. */
  const keepPage = (event: DragEvent) => {
    const onField = event.target instanceof HTMLInputElement && event.target.type === "file";
    if (dragKind(event) === "files" && !onField) event.preventDefault();
  };

  onSettled(() => {
    const host = props.host();
    host.addEventListener("dragover", over);
    host.addEventListener("drop", drop);
    window.addEventListener("dragover", keepPage);
    window.addEventListener("drop", keepPage);
    return () => {
      host.removeEventListener("dragover", over);
      host.removeEventListener("drop", drop);
      window.removeEventListener("dragover", keepPage);
      window.removeEventListener("drop", keepPage);
    };
  });

  return (
    <Show when={dropped()} keyed>
      {(what) => (
        <UploadDialog dropped={what} gameId={props.gameId} onClose={() => setDropped(undefined)} />
      )}
    </Show>
  );
}

function UploadDialog(props: { dropped: Dropped; gameId: string; onClose: () => void }) {
  const [sending, setSending] = createSignal<number | undefined>();
  const [problems, setProblems] = createSignal<string[]>([]);
  const { files } = props.dropped;
  const tooLarge = files.filter((file) => file.size > LIBRARY_IMAGE_SIZE_MAX);
  const accepted = files.filter((file) => file.size <= LIBRARY_IMAGE_SIZE_MAX);
  const size = formatFileSize(accepted.reduce((sum, file) => sum + file.size, 0));
  const question = () => {
    const [only] = accepted;
    return accepted.length === 1 && only
      ? m.map_upload_one({ name: only.name, size })
      : m.map_upload_many({ count: accepted.length, size });
  };

  // One at a time, like the Assets tab; several files go down in steps, not in one pile.
  const upload = async () => {
    const { gameId, dropped } = props;
    const failed: string[] = [];
    for (const [index, file] of accepted.entries()) {
      setSending(index + 1);
      try {
        const asset: Asset = await api.uploadAsset(gameId, file, {
          name: file.name,
          signal: AbortSignal.timeout(LIBRARY_UPLOAD_TIMEOUT_MS),
        });
        libraryUploaded(asset);
        await placeImage(gameId, dropped.sceneId, {
          source: { type: "asset", data: { asset_id: asset.id } },
          x: dropped.x + index,
          y: dropped.y + index,
          free: dropped.free,
        });
      } catch (e) {
        failed.push(`${file.name}: ${libraryErrorText(e)}`);
      }
    }
    setSending(undefined);
    if (failed.length === 0) props.onClose();
    else setProblems(failed);
  };

  return (
    <Modal title={m.assets_upload()} onClose={props.onClose}>
      <form
        class="form"
        onSubmit={(event) => {
          event.preventDefault();
          if (sending() === undefined) void upload();
        }}
      >
        <For each={tooLarge}>
          {(file) => (
            <p class="form-error">
              {`${file.name}: ${m.image_error_too_large({ megabytes: LIBRARY_LIMITS.megabytes })}`}
            </p>
          )}
        </For>
        <Show when={accepted.length > 0 && problems().length === 0}>
          <p>{question()}</p>
        </Show>
        <Show when={sending()}>
          {(index) => (
            <p class="muted" role="status">
              {m.assets_uploading({ index: index(), count: accepted.length })}
            </p>
          )}
        </Show>
        <Show when={problems().length > 0}>
          <div class="form-error" role="alert">
            <For each={problems()}>{(problem) => <p>{problem}</p>}</For>
          </div>
        </Show>
        <div class="doc-editor__buttons">
          <button type="button" class="btn btn--ghost" onClick={() => props.onClose()}>
            {accepted.length === 0 || problems().length > 0
              ? m.dialog_close()
              : m.document_cancel()}
          </button>
          <Show when={accepted.length > 0 && problems().length === 0}>
            <button type="submit" class="btn btn--primary" disabled={sending() !== undefined}>
              {m.document_image_upload()}
            </button>
          </Show>
        </div>
      </form>
    </Modal>
  );
}
