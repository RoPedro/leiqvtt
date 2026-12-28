// What images the server accepts (`crates/protocol/src/asset.rs`), so that files it would
// refuse aren't sent, and the texts for its refusals.

import { ApiRequestError, type Asset } from "@leiqvtt/client-sdk";
import { locale } from "./i18n";
import { m } from "./paraglide/messages.js";

export const IMAGE_TYPES = "image/png,image/jpeg,image/webp";
/** `ASSET_SIZE_MAX`: images uploaded in a document. */
export const DOCUMENT_IMAGE_SIZE_MAX = 10_000_000;
/** `LIBRARY_ASSET_SIZE_MAX`: images uploaded in the Assets tab. */
export const LIBRARY_IMAGE_SIZE_MAX = 50_000_000;

/** `ASSET_SIDE_MAX` and `PLAYER_ASSET_SIDE_MAX`, written for the user. */
export function imageSideMax(isGm: boolean): string {
  return new Intl.NumberFormat(locale()).format(isGm ? 8192 : 4096);
}

/** The text for a refused image, or nothing when the error isn't about the image. */
export function imageErrorText(
  error: unknown,
  limits: { megabytes: number; isGm: boolean },
): string | undefined {
  if (!(error instanceof ApiRequestError)) return undefined;
  switch (error.code) {
    case "asset_too_large":
      return m.image_error_too_large({ megabytes: limits.megabytes });
    case "http_error":
      // No JSON error: a proxy in front of the server may turn its 413 into this.
      return error.status === 413
        ? m.image_error_too_large({ megabytes: limits.megabytes })
        : undefined;
    case "asset_dimensions_too_large":
      return m.image_error_dimensions({ pixels: imageSideMax(limits.isGm) });
    case "asset_type_unsupported":
      return m.image_error_type();
    default:
      return undefined;
  }
}

/** What the library accepts from the GM. */
export const LIBRARY_LIMITS = { megabytes: 50, isGm: true };
/** Large maps over a slow connection take minutes; one that never answers gives up. */
export const LIBRARY_UPLOAD_TIMEOUT_MS = 600_000;

export function libraryErrorText(error: unknown): string {
  const text = imageErrorText(error, LIBRARY_LIMITS);
  if (text !== undefined) return text;
  if (!(error instanceof ApiRequestError)) return m.import_error_network();
  switch (error.code) {
    case "asset_in_use":
      return m.assets_error_in_use();
    case "forbidden":
      return m.document_error_forbidden();
    case "scene_not_found":
      return m.scene_error_not_found();
    case "scene_full":
      return m.map_error_full();
    default:
      return m.games_error_generic({ code: error.code });
  }
}

const uploadListeners = new Set<(asset: Asset) => void>();

/** Tells the Assets tab about an image that was uploaded elsewhere. */
export function libraryUploaded(asset: Asset): void {
  for (const listener of uploadListeners) listener(asset);
}

/** Returns how to stop listening. */
export function onLibraryUpload(listener: (asset: Asset) => void): () => void {
  uploadListeners.add(listener);
  return () => uploadListeners.delete(listener);
}
