//! `GET /ranked/leaderboard`: the members with the most prestige points, by
//! pages, among all of them or those a search is about.
mod answers;

use answers::line;
pub use answers::{
    ClosedLine, LeaderboardReadAnswer, Named, RankedLine, ServerLeaderboardAnswer, named,
};
use runique::prelude::*;

use super::{
    Doing, enter,
    ladder::{self, Ladder, Tier},
};
use base_database::ranked_settings;
use base_database::whole_row::whole_row;
use base_discord_people::identities::{self, Identity};
use base_web::response::Failure;
use base_writing::sent_values::number_in;
use entities_progression::{
    ranked_member::{Column, Entity},
    ranked_season_entry as archived,
};
use guild_core::{
    access::Own,
    leaderboards::{PAGE_SIZE, Page, places, searched},
    network::{data_server, data_server_of},
};

/// The lines given at once to who asks for a number of them.
const MOST_AT_ONCE: f64 = 100.0;
const USUAL_AT_ONCE: f64 = 25.0;
/// The size of the pictures, in pixels.
pub(super) const PICTURE: u16 = 256;
/// The members shown of a closed season.
const ARCHIVED_SHOWN: u64 = 25;

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    search: String,
    page: Option<String>,
    limit: Option<String>,
    offset: Option<String>,
}

/// A member of the ranking: who, their points and their streak.
type Member = (String, i32, i32);

/// The flames shown for a streak, 0 to 5.
pub(super) fn flames(streak_days: i32) -> u8 {
    match streak_days {
        100.. => 5,
        30.. => 4,
        14.. => 3,
        7.. => 2,
        3.. => 1,
        _ => 0,
    }
}

/// A whole number of the address, `usual` when it isn't one.
fn whole_number_or_usual(sent: &str, usual: f64) -> f64 {
    number_in(sent).unwrap_or(usual).floor()
}

/// The members with points, among `user_ids` when there are some.
fn ranked(data_id: &str, user_ids: Option<&[String]>) -> Select<Entity> {
    let ranked = search!(Entity => GuildId eq data_id, Rp gt 0).into_select();
    match user_ids {
        Some(user_ids) => ranked.filter(Column::UserId.is_in(user_ids.iter().map(String::as_str))),
        None => ranked,
    }
}

async fn read_lines(
    db: &ADb,
    ranked: Select<Entity>,
    skipped: u64,
    most: u64,
) -> Result<Vec<Member>, DbErr> {
    ranked
        .select_only()
        .columns([Column::UserId, Column::Rp, Column::StreakDays])
        .order_by_desc(Column::Rp)
        .order_by_asc(Column::UserId)
        .offset(skipped)
        .limit(most)
        .into_tuple()
        .all(db)
        .await
}

/// Some of the first members, and the ladder they climb.
#[derive(Default)]
pub struct Best {
    members: Vec<Member>,
    tiers: Ladder,
    skipped: u64,
}

impl Best {
    pub fn ladder(&self) -> &[Tier] {
        &self.tiers
    }

    pub fn user_ids(&self) -> impl Iterator<Item = &str> {
        self.members.iter().map(|(user_id, ..)| user_id.as_str())
    }

    pub fn lines<'a>(
        &'a self,
        known: &'a HashMap<String, Identity>,
    ) -> Vec<Named<'a, RankedLine<'a>>> {
        self.members
            .iter()
            .zip(self.skipped as i64 + 1..)
            .map(|(member, rank)| line(member, rank, &self.tiers, known))
            .collect()
    }
}

/// The `most` members after the first `skipped` ones.
pub async fn best(db: &ADb, data_id: &str, skipped: u64, most: u64) -> Result<Best, DbErr> {
    let (settings, members) = tokio::try_join!(
        ranked_settings::settings(db, data_id),
        read_lines(db, ranked(data_id, None), skipped, most),
    )?;
    Ok(Best {
        members,
        tiers: ladder::in_force(settings.as_ref()),
        skipped,
    })
}

/// How a season ended for the ranking.
#[derive(Default)]
pub struct ClosedSeason {
    entries: Vec<archived::Model>,
    tiers: Ladder,
}

impl ClosedSeason {
    pub fn user_ids(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.user_id.as_str())
    }

    pub fn lines<'a>(
        &'a self,
        known: &'a HashMap<String, Identity>,
    ) -> Vec<Named<'a, ClosedLine<'a>>> {
        self.entries
            .iter()
            .map(|entry| {
                let line = ClosedLine {
                    entry: whole_row(entry),
                    tier: ladder::by_key(Some(&entry.tier_key), &self.tiers),
                };
                named(line, &entry.user_id, known)
            })
            .collect()
    }
}

/// How a season ended for the ranking, with the tier each one had reached.
pub async fn of_closed_season(
    db: &ADb,
    data_id: &str,
    season_id: &str,
) -> Result<ClosedSeason, DbErr> {
    let entries = search!(
        archived::Entity => GuildId eq data_id, SeasonId eq season_id, asc Rank
    )
    .limit(ARCHIVED_SHOWN)
    .all(db);
    let (settings, entries) = tokio::join!(ranked_settings::settings(db, data_id), entries);
    // Without its ladder, the season is still shown, without the tiers.
    let tiers = settings.map(|settings| ladder::in_force(settings.as_ref()));
    Ok(ClosedSeason {
        entries: entries?,
        tiers: tiers.unwrap_or_default(),
    })
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server_of(db, guild_id, Entity).await;

    // Asked by number of lines, as the bot's widgets do.
    if asked.page.is_none()
        && asked.search.trim().is_empty()
        && let Some(limit) = &asked.limit
    {
        let most = whole_number_or_usual(limit, USUAL_AT_ONCE).clamp(1.0, MOST_AT_ONCE) as u64;
        let skipped = asked
            .offset
            .as_deref()
            .map_or(0.0, |sent| whole_number_or_usual(sent, 0.0));
        let best = best(db, &data_id, skipped.max(0.0) as u64, most).await?;
        // Without the names when they can't be read.
        let user_ids: Vec<&str> = best.user_ids().collect();
        let known = identities::of_members(db, guild_id, &user_ids, PICTURE).await;
        let known = known.unwrap_or_default();
        let leaderboard = best.lines(&known);
        return Ok(Json(ServerLeaderboardAnswer { leaderboard }).into_response());
    }

    let member_data_id = data_server(db, guild_id).await;
    let searched = searched(db, &member_data_id, &asked.search).await?;
    let among = searched.as_ref().map(|found| found.user_ids.as_slice());
    let total = ranked(&data_id, among).count(db).await?;
    let page = Page::of(asked.page.as_deref(), total);
    let (settings, members) = tokio::try_join!(
        ranked_settings::settings(db, &data_id),
        read_lines(db, ranked(&data_id, among), page.skipped(), PAGE_SIZE),
    )?;
    let tiers = ladder::in_force(settings.as_ref());
    // A search doesn't change where a member stands on the server.
    let ranks = async {
        if searched.is_none() {
            return Ok((page.skipped() as i64 + 1..).take(members.len()).collect());
        }
        let points: Vec<i32> = members.iter().map(|(_, points, _)| *points).collect();
        let places = places(db, ranked(&data_id, None), Column::Rp, &points).await?;
        let ranks = points
            .iter()
            .map(|points| places.get(points).copied().unwrap_or(1));
        Ok::<Vec<i64>, DbErr>(ranks.collect())
    };
    let user_ids: Vec<&str> = members
        .iter()
        .map(|(user_id, ..)| user_id.as_str())
        .collect();
    let (ranks, known) = tokio::join!(
        ranks,
        identities::of_members(db, guild_id, &user_ids, PICTURE),
    );
    let known = known.unwrap_or_default();
    let rows = members
        .iter()
        .zip(ranks?)
        .map(|(member, rank)| line(member, rank, &tiers, &known))
        .collect();
    Ok(Json(LeaderboardReadAnswer {
        rows,
        total,
        page: page.number,
        page_count: page.count,
        search_limited: searched.is_some_and(|found| found.is_limited),
    })
    .into_response())
}
