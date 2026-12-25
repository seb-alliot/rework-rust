//! `GET /seasons` and `GET /seasons/{season_id}/leaderboard`: the seasons of a
//! server, and where its members stand in them.
use crate::ranked_seasons::season_standings::ShownTotal;
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{
    season_rewards,
    season_standings::{self, SHOWN},
    seasons::{SEASONS, SeasonInPath},
};
use crate::enter_to_read;
use base::{
    cache,
    common::{database::whole_row::whole_row, web::response::Failure},
    discord::{
        people::identities::{self, Identity},
        rights::bot_rights,
    },
};
use entities_progression::{
    leveling_season as season, leveling_season::SeasonStatus, season_snapshot as archived,
};
use guild_core::{
    access::Own,
    language,
    leaderboards::{all_with_identity, members_of},
    network::data_server,
};
use guild_prestige::leaderboard as prestige;

/// The module of the prestige points, which have their own ranking.
const PRESTIGE: &str = "prestige";
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

/// The pieces of the announcements of a season, under the bot's texts.
const ANNOUNCEMENT: [(&str, &str); 14] = [
    ("startTitle", "start_title"),
    ("startBody", "start_body"),
    ("rewardsHeading", "rewards_heading"),
    ("topRoleLine", "top_role_line"),
    ("rewardCoins", "reward_coins"),
    ("endTitle", "end_title"),
    ("endLine", "end_line"),
    ("endEmpty", "end_empty"),
    ("rewardsGivenHeading", "rewards_given_heading"),
    ("reminderTitle", "reminder_title"),
    ("reminderBody", "reminder_body"),
    ("tiersHeading", "tiers_heading"),
    ("tierLine", "tier_line"),
    ("tierReachedLine", "tier_reached_line"),
];

/// The announcements in the language of the server, their `{holes}` left for
/// the page to fill.
fn announcement(lang: Lang) -> Value {
    let mut texts: Map<String, Value> = ANNOUNCEMENT
        .iter()
        .map(|(piece, key)| {
            let text = lang.get(&format!("bot.b2_season_{key}"));
            (ToString::to_string(piece), json!(text))
        })
        .collect();
    texts.insert("locale".to_string(), json!(lang.code()));
    Value::Object(texts)
}

/// A season with only what can be read of its rewards and its figures.
fn season_as_json(season: &season::Model) -> Value {
    let mut shown = whole_row(season);
    shown["rewards"] = json!(season_rewards::of_ranks(season.rewards.as_ref()));
    shown["tiers"] = json!(season_rewards::of_tiers(season.tiers.as_ref()));
    shown["grantedRewards"] = json!(season_rewards::given(season.granted_rewards.as_ref()));
    shown["stats"] = json!(season_rewards::figures(season.stats.as_ref()));
    shown
}

/// How many members were written down at the end of each season.
async fn archived_members(
    db: &ADb,
    seasons: &[season::Model],
) -> Result<HashMap<String, i64>, DbErr> {
    let counts: Vec<(String, i64)> = archived::Entity::find()
        .select_only()
        .column(archived::Column::SeasonId)
        .column_as(archived::Column::Id.count(), "members")
        .filter(archived::Column::SeasonId.is_in(seasons.iter().map(|season| season.id.as_str())))
        .group_by(archived::Column::SeasonId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(counts.into_iter().collect())
}

/// Who the members of two leaderboards are, read once for both; nobody when
/// they can't be read.
async fn known_members(
    db: &ADb,
    guild_id: &str,
    lines: [&[Value]; 2],
) -> HashMap<String, Identity> {
    let mut user_ids = members_of(lines[0]);
    for user_id in members_of(lines[1]) {
        if !user_ids.contains(&user_id) {
            user_ids.push(user_id);
        }
    }
    let known = identities::of_members(db, guild_id, &user_ids, PICTURE).await;
    known.unwrap_or_default()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonReadingAnswer {
    pub seasons: Vec<Value>,
    pub active_season: Option<Value>,
    pub active_leaderboard: Vec<Value>,
    pub active_totals: Option<ShownTotal>,
    pub announcement: Value,
    pub bot_role_access: Option<Value>,
    pub active_ranked_leaderboard: Vec<Value>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sections = enter_to_read(db, &member, SEASONS).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;

    let seasons = season::Entity::find()
        .filter(season::Column::GuildId.eq(data_id.as_str()))
        .order_by_desc(season::Column::Number)
        .all(db)
        .await?;
    let active = seasons
        .iter()
        .find(|season| season.status == SeasonStatus::Active);
    let of_active = async {
        let Some(active) = active else {
            return Ok((Vec::new(), None));
        };
        let kept_out = season_standings::kept_out(db, guild_id).await?;
        let season = (active.id.as_str(), active.start_date);
        let (first, totals) = tokio::try_join!(
            season_standings::under_way(db, guild_id, &data_id, season, &kept_out),
            season_standings::totals(db, &data_id, &active.id, &kept_out),
        )?;
        Ok::<_, DbErr>((first, Some(totals)))
    };
    // With the module off, old points would look as if they still counted.
    let has_prestige = sections.runs(PRESTIGE);
    let of_prestige = async {
        if has_prestige {
            let best = prestige::best(db, &data_id, 0, SHOWN).await;
            best.unwrap_or_default()
        } else {
            Vec::new()
        }
    };
    let spoken = async {
        let chosen = cache::server_language::chosen(&engine, guild_id).await;
        language::spoken(guild_id, chosen.as_deref()).await
    };
    let (archived, of_active, prestige, lang, bot_rights) = tokio::join!(
        archived_members(db, &seasons),
        of_active,
        of_prestige,
        spoken,
        bot_rights::on_server(guild_id),
    );
    let archived = archived?;
    let (first, totals) = of_active?;
    let known = known_members(db, guild_id, [&first, &prestige]).await;

    let listed: Vec<Value> = seasons
        .iter()
        .map(|season| {
            let members = archived.get(&season.id).copied().unwrap_or(0);
            let mut shown = season_as_json(season);
            shown["_count"] = json!({ "snapshots": members });
            shown
        })
        .collect();
    Ok(Json(SeasonReadingAnswer {
        seasons: listed,
        active_season: active.map(season_as_json),
        active_leaderboard: all_with_identity(first, &known),
        active_totals: totals,
        announcement: announcement(lang),
        bot_role_access: bot_rights.map(|bot| bot.over_roles()),
        active_ranked_leaderboard: all_with_identity(prestige, &known),
    })
    .into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardAnswer {
    pub leaderboard: Vec<Value>,
    pub ranked_standings: Vec<Value>,
}

pub async fn read_leaderboard(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SeasonInPath { season_id }): Path<SeasonInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, SEASONS).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;

    let asked: Option<(SeasonStatus, NaiveDateTime)> = season::Entity::find()
        .select_only()
        .columns([season::Column::Status, season::Column::StartDate])
        .filter(season::Column::Id.eq(season_id.as_str()))
        .filter(season::Column::GuildId.eq(data_id.as_str()))
        .into_tuple()
        .one(db)
        .await?;
    let first = match asked {
        None => Vec::new(),
        Some((SeasonStatus::Active, start)) => {
            let kept_out = season_standings::kept_out(db, guild_id).await?;
            let season = (season_id.as_str(), start);
            season_standings::under_way(db, guild_id, &data_id, season, &kept_out).await?
        }
        Some(_) => season_standings::at_the_end(db, guild_id, &season_id).await?,
    };
    let prestige = prestige::of_closed_season(db, &data_id, &season_id).await;
    let prestige = prestige.unwrap_or_default();
    let known = known_members(db, guild_id, [&first, &prestige]).await;
    Ok(Json(LeaderboardAnswer {
        leaderboard: all_with_identity(first, &known),
        ranked_standings: all_with_identity(prestige, &known),
    })
    .into_response())
}
