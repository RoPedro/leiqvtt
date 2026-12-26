import type { Asset } from "@leiqvtt/client-sdk";
import { createSignal, For, onSettled, Show } from "solid-js";
import { api } from "../api";
import { AssetImage } from "../components/AssetImage";
import { Modal } from "../components/Modal";
import { m } from "../paraglide/messages.js";

/** A dialog to choose one image of the game's library (what this user may see of it). */
export function AssetPicker(props: {
  gameId: string;
  onPick: (asset: Asset) => void;
  onClose: () => void;
}) {
  const [assets, setAssets] = createSignal<Asset[] | undefined>();
  const [failed, setFailed] = createSignal(false);
  const [query, setQuery] = createSignal("");
  onSettled(() => {
    let current = true;
    api.assets(props.gameId).then(
      (list) => current && setAssets(list.assets),
      () => current && setFailed(true),
    );
    return () => {
      current = false;
    };
  });
  const nameOf = (asset: Asset) => asset.name || m.assets_unnamed();
  const matching = () => {
    const words = query().trim().toLocaleLowerCase();
    return (assets() ?? []).filter((asset) => nameOf(asset).toLocaleLowerCase().includes(words));
  };

  return (
    <Modal title={m.assets_pick_title()} onClose={props.onClose}>
      <input
        class="documents__search asset-picker__search"
        type="search"
        placeholder={m.documents_search()}
        aria-label={m.documents_search()}
        value={query()}
        onInput={(event) => setQuery(event.currentTarget.value)}
      />
      <Show when={failed()}>
        <p class="form-error" role="alert">
          {m.assets_load_error()}
        </p>
      </Show>
      <Show when={assets() !== undefined && matching().length === 0}>
        <p class="placeholder">{m.documents_empty()}</p>
      </Show>
      <ul class="asset-grid asset-picker__grid">
        <For each={matching()} keyed={(asset) => asset.id}>
          {(asset) => (
            <li>
              <button
                type="button"
                class="asset-card asset-card--choice"
                title={nameOf(asset())}
                onClick={() => {
                  props.onPick(asset());
                  props.onClose();
                }}
              >
                <span class="asset-card__picture">
                  <AssetImage assetId={asset().id} alt="" thumbnail />
                </span>
                <span class="asset-card__name">{nameOf(asset())}</span>
              </button>
            </li>
          )}
        </For>
      </ul>
    </Modal>
  );
}
