//! What earns points for a clan, and the points given or taken by hand.
use runique::prelude::serde_json::json;
use runique::{http::request::Request as Page, prelude::*};

use super::{
    answer::{LevelCurve, Levels, Overview},
    version_of,
};
use guild_clans::formulaires::{ClansSettings, HandGivenPoints};
use guild_core::access::Own;
use guild_leveling as leveling;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    forms::form_choices::Choice,
    page::member_visit::Visit,
    writing::translated_texts::{Texts, texts},
};

/// What `points.js` says of the scale as it is set.
const DRAWN: &[&str] = &["clan_preview_level_n", "clan_reference_level_hint"];

/// The points given by hand to a clan, or to a member.
#[derive(Serialize)]
pub struct Giving {
    form: HandGivenPoints,
    is_member: bool,
    /// To pick from; empty for a member.
    clans: Vec<Choice>,
}

#[derive(Serialize)]
pub struct PointsTab {
    form: ClansSettings,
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
    to_clan: Giving,
    to_member: Giving,
    drawn: Texts,
}

/// `is_member`: given to a member rather than to a clan.
pub fn giving(overview: Option<&Overview>, is_member: bool, request: &Page) -> Giving {
    let clans = overview.map(|overview| overview.clans.as_slice());
    Giving {
        form: request.form(HandGivenPoints::NAME),
        is_member,
        clans: clans
            .filter(|_| !is_member)
            .unwrap_or_default()
            .iter()
            .map(|clan| Choice {
                id: clan.id.clone(),
                name: clan.name.clone(),
            })
            .collect(),
    }
}

pub async fn load(visit: &Visit, overview: &Overview, request: &Page) -> PointsTab {
    let to_clan = giving(Some(overview), false, request);
    let settings = json!({
        "clanXpFromLevelUp": overview.clan_xp_from_level_up,
        "clanXpPerLevelUp": overview.clan_xp_per_level_up,
        "clanXpLevelUpProportional": overview.clan_xp_level_up_proportional,
        "clanXpReferenceLevel": overview.clan_xp_reference_level,
        "clanXpFromBoost": overview.clan_xp_from_boost,
        "clanXpPerBoost": overview.clan_xp_per_boost,
        "clans": to_clan.clans,
    });
    PointsTab {
        form: request.form(ClansSettings::NAME),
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
        to_clan,
        to_member: giving(None, true, request),
        drawn: texts(DRAWN),
    }
}
