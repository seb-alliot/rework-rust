//! `GET /seasons` and `GET /seasons/{season_id}/leaderboard`: the seasons of a
//! server, and where its members stand in them.
use std::{borrow::Cow, collections::BTreeMap};

use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::Lang};

use super::{
    season_rewards,
    season_standings::{self, Counted, SHOWN, SeasonLine, ShownTotal},
    seasons::{SEASONS, SeasonInPath},
};
use crate::enter_to_read;
use base_database::{db::now, whole_row::whole_row};
use base_discord::rights::bot_rights;
use base_discord_people::identities::{self, Identity};
use base_redis::server_language;
use base_web::response::Failure;
use entities_progression::{
    leveling_season as season, leveling_season::SeasonStatus, season_snapshot as archived,
};
use guild_core::{access::Own, language, network::data_server_of};
use guild_prestige::leaderboard::{self as prestige, ClosedLine, Named, RankedLine, named};

/// The module of the prestige points, which have their own ranking.
const PRESTIGE: &str = "prestige";
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

/// The pieces of the announcements of a season, under the bot's texts.
const ANNOUNCEMENT: [(&str, &str); 14] = [
    ("startTitle", "bot.b2_season_start_title"),
    ("startBody", "bot.b2_season_start_body"),
    ("rewardsHeading", "bot.b2_season_rewards_heading"),
    ("topRoleLine", "bot.b2_season_top_role_line"),
    ("rewardCoins", "bot.b2_season_reward_coins"),
    ("endTitle", "bot.b2_season_end_title"),
    ("endLine", "bot.b2_season_end_line"),
    ("endEmpty", "bot.b2_season_end_empty"),
    ("rewardsGivenHeading", "bot.b2_season_rewards_given_heading"),
    ("reminderTitle", "bot.b2_season_reminder_title"),
    ("reminderBody", "bot.b2_season_reminder_body"),
    ("tiersHeading", "bot.b2_season_tiers_heading"),
    ("tierLine", "bot.b2_season_tier_line"),
    ("tierReachedLine", "bot.b2_season_tier_reached_line"),
];

type Announcement = BTreeMap<&'static str, Cow<'static, str>>;

/// The announcements in the language of the server, their `{holes}` left for
/// the page to fill.
fn announcement(lang: Lang) -> Announcement {
    let texts = ANNOUNCEMENT
        .iter()
        .map(|(piece, key)| (*piece, lang.get(key)));
    texts.chain([("locale", lang.code().into())]).collect()
}

/// A season with only what can be read of its rewards and its figures.
fn season_as_json(season: &season::Model) -> Value {
    let mut shown = whole_row(season);
    shown["rewards"] = season_rewards::of_ranks(season.rewards.as_ref()).into();
    shown["tiers"] = season_rewards::of_tiers(season.tiers.as_ref()).into();
    shown["grantedRewards"] = season_rewards::given(season.granted_rewards.as_ref()).into();
    shown["stats"] = season_rewards::figures(season.stats.as_ref()).into();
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
async fn known_members<'a>(
    db: &ADb,
    guild_id: &str,
    first: &'a [SeasonLine],
    prestige: impl Iterator<Item = &'a str>,
) -> HashMap<String, Identity> {
    let first = first.iter().map(|line| line.user_id.as_str());
    let user_ids = identities::once_each(first.chain(prestige));
    let known = identities::of_members(db, guild_id, &user_ids, PICTURE).await;
    known.unwrap_or_default()
}

fn named_lines<'a>(
    lines: &'a [SeasonLine],
    known: &'a HashMap<String, Identity>,
) -> Vec<Named<'a, &'a SeasonLine>> {
    lines
        .iter()
        .map(|line| named(line, &line.user_id, known))
        .collect()
}

/// A season of the list, with how many members were written down at its end.
#[derive(Serialize)]
pub struct ListedSeason<'a> {
    #[serde(flatten)]
    pub season: &'a Value,
    #[serde(rename = "_count")]
    pub count: SeasonCount,
}

#[derive(Serialize)]
pub struct SeasonCount {
    pub snapshots: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonReadingAnswer<'a> {
    pub seasons: Vec<ListedSeason<'a>>,
    pub active_season: Option<&'a Value>,
    pub active_leaderboard: Vec<Named<'a, &'a SeasonLine>>,
    pub active_totals: Option<ShownTotal>,
    pub announcement: Announcement,
    pub bot_role_access: Option<Value>,
    pub active_ranked_leaderboard: Vec<Named<'a, RankedLine<'a>>>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sections = enter_to_read(db, &member, SEASONS).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server_of(db, guild_id, season::Entity).await;

    let seasons = search!(season::Entity => GuildId eq data_id.as_str(), desc Number)
        .all(db)
        .await?;
    let active_at = seasons
        .iter()
        .position(|season| season.status == SeasonStatus::Active);
    let of_active = async {
        let Some(active) = active_at.map(|at| &seasons[at]) else {
            return Ok((Vec::new(), None));
        };
        let kept_out = season_standings::kept_out(db, guild_id).await?;
        let counted = Counted {
            season_id: &active.id,
            start: active.start_date,
            end: now(),
        };
        let (first, totals) = tokio::try_join!(
            season_standings::under_way(db, guild_id, &data_id, counted, &kept_out, SHOWN),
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
            prestige::Best::default()
        }
    };
    let spoken = async {
        let chosen = server_language::chosen(&engine, guild_id).await;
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
    let known = known_members(db, guild_id, &first, prestige.user_ids()).await;

    let shown: Vec<Value> = seasons.iter().map(season_as_json).collect();
    let listed = seasons
        .iter()
        .zip(&shown)
        .map(|(row, season)| ListedSeason {
            season,
            count: SeasonCount {
                snapshots: archived.get(&row.id).copied().unwrap_or(0),
            },
        })
        .collect();
    Ok(Json(SeasonReadingAnswer {
        seasons: listed,
        active_season: active_at.map(|at| &shown[at]),
        active_leaderboard: named_lines(&first, &known),
        active_totals: totals,
        announcement: announcement(lang),
        bot_role_access: bot_rights.map(|bot| bot.over_roles()),
        active_ranked_leaderboard: prestige.lines(&known),
    })
    .into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardAnswer<'a> {
    pub leaderboard: Vec<Named<'a, &'a SeasonLine>>,
    pub ranked_standings: Vec<Named<'a, ClosedLine<'a>>>,
}

pub async fn read_leaderboard(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SeasonInPath { season_id }): Path<SeasonInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, SEASONS).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server_of(db, guild_id, season::Entity).await;

    let asked: Option<(SeasonStatus, NaiveDateTime)> = search!(season::Entity =>
        Id eq season_id.as_str(), GuildId eq data_id.as_str())
    .into_select()
    .select_only()
    .columns([season::Column::Status, season::Column::StartDate])
    .into_tuple()
    .one(db)
    .await?;
    let first = async {
        match asked {
            None => Ok(Vec::new()),
            Some((SeasonStatus::Active, start)) => {
                let kept_out = season_standings::kept_out(db, guild_id).await?;
                let counted = Counted {
                    season_id: &season_id,
                    start,
                    end: now(),
                };
                season_standings::under_way(db, guild_id, &data_id, counted, &kept_out, SHOWN).await
            }
            Some(_) => season_standings::at_the_end(db, guild_id, &season_id).await,
        }
    };
    let (first, prestige) =
        tokio::join!(first, prestige::of_closed_season(db, &data_id, &season_id));
    let first = first?;
    let prestige = prestige.unwrap_or_default();
    let known = known_members(db, guild_id, &first, prestige.user_ids()).await;
    Ok(Json(LeaderboardAnswer {
        leaderboard: named_lines(&first, &known),
        ranked_standings: prestige.lines(&known),
    })
    .into_response())
}
