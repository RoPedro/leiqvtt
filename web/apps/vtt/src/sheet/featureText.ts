// Translated words for sheet features and their errors.

import type { SheetFeature, SheetFeatureAction } from "@leiqvtt/client-sdk";
import { m } from "../paraglide/messages.js";

export function featureActionName(action: SheetFeatureAction): string {
  switch (action) {
    case "action":
      return m.sheet_feature_action_action();
    case "bonus":
      return m.sheet_feature_action_bonus();
    case "reaction":
      return m.sheet_feature_action_reaction();
  }
}

/** "Barbarian, level 1", or only the origin for feats. */
export function featureOrigin(feature: SheetFeature): string {
  return feature.level === undefined
    ? feature.origin
    : m.sheet_features_origin_level({ origin: feature.origin, level: feature.level });
}

export function featureErrorText(code: string): string {
  switch (code) {
    case "sheet_class_invalid":
      return m.sheet_error_class();
    case "sheet_race_invalid":
      return m.sheet_error_race();
    case "sheet_background_invalid":
      return m.sheet_error_background();
    case "sheet_feature_invalid":
      return m.sheet_error_feature();
    case "sheet_feature_not_found":
      return m.sheet_error_feature_gone();
    case "compendium_entry_not_found":
      return m.sheet_error_entry_hidden();
    case "forbidden":
      return m.sheet_error_forbidden();
    case "network":
      return m.import_error_network();
    default:
      return m.games_error_generic({ code });
  }
}
