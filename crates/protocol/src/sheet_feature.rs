//! A sheet's class and features (docs/CLASS_SHEETS.md §6.2 and §6.6). The player picks a
//! class and subclass from the compendium; the server lists the features they give at the
//! sheet's level. The sheet stores references, so texts always come from the compendium.
//!
//! Under `/campaigns/{id}/documents/{document_id}/sheet`:
//! - `PUT …/class` with [`SetSheetClassRequest`] → [`SheetFeatures`]. Also gives the
//!   class's saving throw proficiencies and spellcasting ability.
//! - `GET …/features` → [`SheetFeatures`]
//! - `PATCH …/features` with [`UpdateSheetFeatureRequest`] → [`SheetFeatures`]: hides,
//!   adds or relabels one feature.
//! - `GET …/features/text?kind=…&key=…` → [`SheetFeatureText`]: a feature's full text. Also
//!   takes [`SheetClassInfo::about`], the subclass's, race's or background's description. Someone who may only look
//!   at the sheet gets `compendium_entry_not_found` for a text their compendium hides
//!   (`all_editions=true`: their own "show all editions" choice).
//! - `POST …/features/share` with [`SheetFeatureRef`] → [`SheetFeatureText`], posted to the
//!   chat as [`crate::ChatBody::SheetFeature`]. Everyone who gets the message can read it,
//!   even when their compendium hides the entry; nothing else becomes visible.
//!
//! Errors: those of the sheet, `compendium_entry_not_found` (404, no such entry or hidden
//! from this user), `sheet_feature_not_found` (404), `sheet_class_invalid` (422, not a
//! class, or a subclass of another class), `sheet_feature_invalid` (422, that kind of
//! entry isn't a feature, or too many changes).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{CompendiumEntry, SheetGrantChoice, SheetGrantLine};

/// What using a feature costs on a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SheetFeatureAction {
    Action,
    Bonus,
    Reaction,
}

/// A hand-set action type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SheetFeatureActionChoice {
    /// Follow the compendium again.
    Auto,
    /// No label.
    None,
    Action,
    Bonus,
    Reaction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SheetFeatureStatus {
    Shown,
    /// Hidden by hand; it can be brought back.
    Hidden,
    /// An optional class feature the player hasn't taken.
    Optional,
}

/// Which of the character's choices gives a feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SheetFeatureGiver {
    /// The class or subclass.
    Class,
    /// The race or subrace.
    Race,
    Background,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetFeature {
    /// `class_feature`, `subclass_feature`, `optional_feature`, `feat`, `race_trait` or
    /// `background_feature`. The last two aren't compendium entries: their keys are only
    /// good for this sheet.
    pub kind: String,
    pub key: String,
    pub name: String,
    /// Where it comes from: the class's, subclass's, race's, background's or book's name.
    pub origin: String,
    /// Missing when it was added by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub given_by: Option<SheetFeatureGiver>,
    /// The level it's gained at; missing for feats, optional features and backgrounds'.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub level: Option<i32>,
    /// Missing when it needs no action, or nobody can tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub action: Option<SheetFeatureAction>,
    pub status: SheetFeatureStatus,
    /// Added by hand, not given by the class: hiding it removes it.
    pub added: bool,
}

/// A sheet's class or subclass, race or subrace, or background.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetClassInfo {
    pub key: String,
    pub name: String,
    pub source: String,
    /// A subclass's, race's or background's description, for `…/features/text`. A subrace's includes
    /// its race's, so only the last one chosen has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub about: Option<SheetFeatureRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetFeatures {
    pub document_id: String,
    /// The level the list was made for.
    pub level: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub class: Option<SheetClassInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subclass: Option<SheetClassInfo>,
    /// The level at which the class picks a subclass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subclass_level: Option<i32>,
    /// Sides of the class's hit die.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hit_die: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub race: Option<SheetClassInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subrace: Option<SheetClassInfo>,
    /// What the race lets the player pick.
    #[serde(default)]
    pub race_choices: Vec<SheetGrantChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub background: Option<SheetClassInfo>,
    /// What the background lets the player pick, feats included.
    #[serde(default)]
    pub background_choices: Vec<SheetGrantChoice>,
    /// Armor, weapons, tools and languages, from the race, the background and the class. Skills are
    /// on the sheet itself ([`crate::Sheet::skills`]).
    #[serde(default)]
    pub proficiencies: Vec<SheetGrantLine>,
    /// By level, the class's before the subclass's, then those added by hand, then the
    /// race's traits, then the background's features and feats.
    pub features: Vec<SheetFeature>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetSheetClassRequest {
    /// The class's compendium key; missing to remove the class.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub class_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subclass_key: Option<String>,
    /// The viewer's own "show all editions" choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub all_editions: Option<bool>,
}

/// A feature by its compendium entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetFeatureRef {
    pub kind: String,
    pub key: String,
}

/// Only what is sent changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateSheetFeatureRequest {
    pub kind: String,
    pub key: String,
    /// `false` hides or removes the feature. `true` brings it back, takes an optional one,
    /// or adds any other feature this user may read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shown: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub action: Option<SheetFeatureActionChoice>,
    /// The viewer's own "show all editions" choice, when adding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub all_editions: Option<bool>,
}

/// A feature with its text, read from a sheet or shared in the chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetFeatureText {
    pub document_id: String,
    /// The sheet's name when it was read.
    pub sheet_name: String,
    pub feature: SheetFeature,
    /// The entries that describe it, oldest first: later ones improve it.
    pub parts: Vec<CompendiumEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sheet_feature_json_round_trip() -> Result<(), serde_json::Error> {
        let feature = SheetFeature {
            kind: "class_feature".into(),
            key: "fury|tester|tst|1|tst".into(),
            name: "Fury".into(),
            origin: "Tester".into(),
            given_by: Some(SheetFeatureGiver::Class),
            level: Some(1),
            action: Some(SheetFeatureAction::Bonus),
            status: SheetFeatureStatus::Shown,
            added: false,
        };
        let text = SheetFeatureText {
            document_id: "d".into(),
            sheet_name: "Thorin".into(),
            feature: feature.clone(),
            parts: Vec::new(),
        };
        let body = crate::ChatBody::SheetFeature { shared: text };
        let value = serde_json::to_value(&body)?;
        assert_eq!(value["type"], "sheet_feature");
        assert_eq!(value["data"]["shared"]["feature"]["action"], "bonus");
        assert_eq!(serde_json::from_value::<crate::ChatBody>(value)?, body);

        let list = SheetFeatures {
            document_id: "d".into(),
            level: 3,
            class: Some(SheetClassInfo {
                key: "tester|tst".into(),
                name: "Tester".into(),
                source: "TST".into(),
                about: None,
            }),
            subclass: None,
            subclass_level: Some(3),
            hit_die: Some(12),
            race: None,
            subrace: None,
            race_choices: Vec::new(),
            background: None,
            background_choices: Vec::new(),
            proficiencies: Vec::new(),
            features: vec![feature],
        };
        let value = serde_json::to_value(&list)?;
        assert_eq!(value["features"][0]["status"], "shown");
        assert_eq!(serde_json::from_value::<SheetFeatures>(value)?, list);

        let request: UpdateSheetFeatureRequest =
            serde_json::from_value(json!({"kind": "feat", "key": "x|tst", "action": "auto"}))?;
        assert_eq!(request.action, Some(SheetFeatureActionChoice::Auto));
        assert_eq!(request.shown, None);
        Ok(())
    }
}
