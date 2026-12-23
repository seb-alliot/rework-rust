//! What earns points for a clan, and the points given or taken by hand.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    answer::{LevelCurve, Levels, Overview},
    version_of,
};
use crate::guild::access::Own;
use crate::guild::leveling;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    form_choices::Choice,
    member_visit::Visit,
    translated_texts::{Texts, texts},
};

/// What `points.js` says: the scale as it is set, and what became of the
/// points given by hand.
const DRAWN: &[&str] = &[
    "clan_err_add_clan_points",
    "clan_err_add_member_points",
    "clan_err_invalid_amount",
    "clan_err_remove_clan_points",
    "clan_err_remove_member_points",
    "clan_points_debt_repaid",
    "clan_preview_level_n",
    "clan_reference_level_hint",
    "clan_success_member_points_adjusted",
    "clan_success_points_adjusted",
];

#[derive(Serialize)]
pub struct PointsTab {
    /// Of the settings its form holds, and of the clans to pick from.
    version: String,
    by_level_up: bool,
    points_by_level_up: i64,
    is_proportional: bool,
    reference_level: i64,
    by_boost: bool,
    points_by_boost: i64,
    /// What a level costs on this server; none for the usual curve.
    curve: Option<LevelCurve>,
    clans: Vec<Choice>,
    drawn: Texts,
}

pub async fn load(visit: &Visit, overview: &Overview) -> PointsTab {
    let clans: Vec<Choice> = overview
        .clans
        .iter()
        .map(|clan| Choice {
            id: clan.id.clone(),
            name: clan.name.clone(),
        })
        .collect();
    let settings = json!({
        "clanXpFromLevelUp": overview.clan_xp_from_level_up,
        "clanXpPerLevelUp": overview.clan_xp_per_level_up,
        "clanXpLevelUpProportional": overview.clan_xp_level_up_proportional,
        "clanXpReferenceLevel": overview.clan_xp_reference_level,
        "clanXpFromBoost": overview.clan_xp_from_boost,
        "clanXpPerBoost": overview.clan_xp_per_boost,
        "clans": clans,
    });
    PointsTab {
        version: version_of(&settings),
        by_level_up: overview.clan_xp_from_level_up,
        points_by_level_up: overview.clan_xp_per_level_up,
        is_proportional: overview.clan_xp_level_up_proportional,
        reference_level: overview.clan_xp_reference_level,
        by_boost: overview.clan_xp_from_boost,
        points_by_boost: overview.clan_xp_per_boost,
        curve: read_answer::<Levels>(leveling::settings::read(
            visit.engine(),
            Own(visit.member.clone()),
        ))
        .await
        .and_then(|levels| levels.config),
        clans,
        drawn: texts(DRAWN),
    }
}
