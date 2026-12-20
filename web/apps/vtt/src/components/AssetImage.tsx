import { createSignal, onSettled, Show } from "solid-js";
import { api } from "../api";

// Images need the bearer token, so they are fetched and shown through object URLs.
// Asset bytes never change, so each is fetched once per page load.
const cache = new Map<string, Promise<string>>();

function objectUrl(assetId: string): Promise<string> {
  let url = cache.get(assetId);
  if (!url) {
    url = api.assetBlob(assetId).then((blob) => URL.createObjectURL(blob));
    url.catch(() => cache.delete(assetId)); // try again next time
    cache.set(assetId, url);
  }
  return url;
}

/** An uploaded image. Shows nothing while loading or if it can't be read. */
export function AssetImage(props: { assetId: string; alt: string; class?: string | undefined }) {
  const [src, setSrc] = createSignal<string | undefined>();
  onSettled(() => {
    let current = true;
    objectUrl(props.assetId).then(
      (url) => current && setSrc(url),
      () => undefined,
    );
    return () => {
      current = false;
    };
  });
  return (
    <Show when={src()}>{(url) => <img src={url()} alt={props.alt} class={props.class} />}</Show>
  );
}
