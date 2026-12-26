// What images the server accepts (`crates/protocol/src/asset.rs`), so that files it would
// refuse aren't sent, and the texts for its refusals.

import { ApiRequestError } from "@leiqvtt/client-sdk";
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
