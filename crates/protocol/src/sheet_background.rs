//! A sheet's background (docs/CLASS_SHEETS.md §6.11).
//!
//! - `PUT /campaigns/{id}/documents/{document_id}/sheet/background` with
//!   [`SetSheetBackgroundRequest`] → [`crate::SheetFeatures`]. Ticks the skills the
//!   background gives and takes back the old one's. The choices are the `background`
//!   entries of `GET /campaigns/{id}/compendium`.
//!
//! Errors: those of the sheet, `compendium_entry_not_found` (404, no such background or
//! hidden from this user), `sheet_background_invalid` (422, a pick it doesn't offer).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::SheetGrant;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetSheetBackgroundRequest {
    /// The background's compendium key; missing to remove it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub background_key: Option<String>,
    /// Everything picked from its choices. Missing: keep the picks while the background
    /// stays the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub picks: Option<Vec<SheetGrant>>,
    /// The viewer's own "show all editions" choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub all_editions: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SheetGrantKind;
    use serde_json::json;

    #[test]
    fn sheet_background_json_round_trip() -> Result<(), serde_json::Error> {
        let value = json!({
            "background_key": "haunted one|rhw",
            "picks": [{"kind": "feat", "value": "survivor|rhw", "name": "Survivor"}]
        });
        let request: SetSheetBackgroundRequest = serde_json::from_value(value.clone())?;
        assert_eq!(
            request.picks.as_deref().map(|p| p[0].kind),
            Some(SheetGrantKind::Feat)
        );
        assert_eq!(serde_json::to_value(&request)?, value);
        assert_eq!(
            serde_json::to_value(SetSheetBackgroundRequest::default())?,
            json!({})
        );
        Ok(())
    }
}
