import { createSignal, onSettled, Show } from "solid-js";
import { api } from "../api";

// Images need the bearer token, so they are fetched and shown through object URLs.
// Asset bytes never change, so each is fetched once per page load.
const cache = new Map<string, Promise<string>>();

function objectUrl(assetId: string, thumbnail: boolean): Promise<string> {
  const key = thumbnail ? `${assetId}/thumbnail` : assetId;
  let url = cache.get(key);
  if (!url) {
    const bytes = thumbnail ? api.assetThumbnail(assetId) : api.assetBlob(assetId);
    url = bytes.then((blob) => URL.createObjectURL(blob));
    url.catch(() => cache.delete(key)); // try again next time
    cache.set(key, url);
  }
  return url;
}

/** An uploaded image. Shows nothing while loading or if it can't be read. */
export function AssetImage(props: {
  assetId: string;
  alt: string;
  class?: string | undefined;
  /** The small version; only library images have one. */
  thumbnail?: boolean;
  /** Makes it draggable. Without it, dragging the picture drags what it is in. */
  onDragStart?: ((event: DragEvent) => void) | undefined;
}) {
  const [src, setSrc] = createSignal<string | undefined>();
  onSettled(() => {
    let current = true;
    objectUrl(props.assetId, props.thumbnail === true).then(
      (url) => current && setSrc(url),
      () => undefined,
    );
    return () => {
      current = false;
    };
  });
  return (
    <Show when={src()}>
      {(url) => (
        <img
          src={url()}
          alt={props.alt}
          class={props.class}
          draggable={props.onDragStart ? "true" : "false"}
          onDragStart={(event) => props.onDragStart?.(event)}
        />
      )}
    </Show>
  );
}
