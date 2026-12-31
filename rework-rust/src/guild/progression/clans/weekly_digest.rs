//! What each clan did in the week, told on Monday morning in its own channel: who carried
//! it, where its points come from, and whether its rank moved.
// Bot: clanDigestService.ts, clanDigestPolicy.ts.
use std::cmp::Reverse;

use runique::{
    chrono::{Datelike, TimeDelta, Timelike, Weekday},
    prelude::*,
    translation::Lang,
};
use sea_query::OnConflict;

use crate::overview::points_of_clans;
use base_database::db::now;
use base_discord::{
    requests::messages::{Embed, Message, post},
    server_content::channels::to_write_in,
};
use base_scheduling::time_zones::zone_of;
use base_web::response::Failure;
use base_writing::{
    bot_texts::{said, said_with},
    format::{grouped_number, iso_date},
};
use entities_community_life::{
    clan, clan_contribution_event as event, clan_weekly_digest as digest,
};
use entities_servers::guild;
use guild_core::{language::spoken_on, network::data_server};
use guild_progression::clans::WHOLE_CLAN;

const COLOUR: u32 = 0x63_66f1;
const MONDAY_HOUR: u32 = 10;
const MOST_CONTRIBUTORS: usize = 5;

/// Posts the digests of the week that aren't yet, on the servers `is_served` keeps. Each
/// hour rather than each Monday: a bot that was off then would skip a week, and every
/// server has its own time.
pub async fn post_those_due(db: &ADb, is_served: fn(&str) -> bool) -> Result<(), DbErr> {
    let servers: Vec<(String, i32, String)> =
        search!(guild::Entity => ClansEnabled eq true, ClanWeeklyDigest eq true)
            .into_select()
            .select_only()
            .columns([
                guild::Column::Id,
                guild::Column::CurrentClanSeason,
                guild::Column::Timezone,
            ])
            .into_tuple()
            .all(db)
            .await?;
    for (guild_id, season, zone) in servers {
        if !is_served(&guild_id) {
            continue;
        }
        let there = Utc::now().with_timezone(&zone_of(Some(&zone)));
        let Some(week) = week_told(there.naive_local()) else {
            continue;
        };
        if let Err(error) = post_on(db, &guild_id, season, &week).await {
            tracing::error!(?error, guild_id, "bilan hebdomadaire des clans en échec");
        }
    }
    Ok(())
}

/// The Monday of the week, which names it; `None` until its digest is due.
fn week_told(there: NaiveDateTime) -> Option<String> {
    let day = there.date();
    let is_early = day.weekday() == Weekday::Mon && there.hour() < MONDAY_HOUR;
    let gone_by = TimeDelta::days(day.weekday().num_days_from_monday().into());
    (!is_early).then(|| (day - gone_by).format("%Y-%m-%d").to_string())
}

async fn post_on(db: &ADb, guild_id: &str, season: i32, week: &str) -> Result<(), Failure> {
    let data_id = data_server(db, guild_id).await;
    let (clans, told) = tokio::try_join!(
        search!(clan::Entity => GuildId eq &data_id, asc Name).all(db),
        search!(digest::Entity => GuildId eq &data_id, WeekKey eq week)
            .into_select()
            .select_only()
            .column(digest::Column::ClanId)
            .into_tuple::<String>()
            .all(db),
    )?;
    let is_awaited =
        |clan: &clan::Model| clan.general_channel_id.is_some() && !told.contains(&clan.id);
    if !clans.iter().any(is_awaited) {
        return Ok(());
    }
    let mut weeks = Weeks::read(db, &data_id, season).await?;
    weeks.rank(&clans);
    let lang = spoken_on(db, guild_id).await;
    for clan in clans.iter().filter(|clan| is_awaited(clan)) {
        // A clan where nothing moved has nothing to read.
        let Some(told) = weeks.embed_of(clan, week, clans.len(), lang) else {
            continue;
        };
        if let Err(error) = post_in(db, guild_id, clan, week, told).await {
            let clan_id = &clan.id;
            tracing::error!(?error, guild_id, clan_id, "bilan du clan non publié");
        }
    }
    Ok(())
}

/// Posts it in the channel of the clan. Marked before it is sent: at worst a week is
/// missing, never told twice.
async fn post_in(
    db: &ADb,
    guild_id: &str,
    clan: &clan::Model,
    week: &str,
    told: Embed,
) -> Result<(), Failure> {
    let Some(channel_id) = &clan.general_channel_id else {
        return Ok(());
    };
    // Looked for before the mark: out of reach now, it gets its digest later.
    let channel = to_write_in(guild_id, channel_id).await?;
    let Some(channel) = channel.filter(|channel| channel.takes_messages()) else {
        let clan_id = &clan.id;
        tracing::warn!(guild_id, clan_id, "salon du clan injoignable, bilan remis");
        return Ok(());
    };
    let mark = digest::ActiveModel {
        id: Set(Uuid::new_v4().to_string()),
        guild_id: Set(clan.guild_id.clone()),
        clan_id: Set(clan.id.clone()),
        week_key: Set(week.to_string()),
        posted_at: Set(now()),
    };
    let marked = digest::Entity::insert(mark)
        .on_conflict(
            OnConflict::columns([digest::Column::ClanId, digest::Column::WeekKey])
                .do_nothing()
                .to_owned(),
        )
        .exec_without_returning(db)
        .await?;
    if marked > 0 {
        post(&channel.id, &Message::embed(told)).await?;
    }
    Ok(())
}

/// What the clans did over the last seven days.
#[derive(Default)]
struct Weeks {
    of_clans: HashMap<String, Week>,
    /// The points of the season.
    totals: HashMap<String, i64>,
    /// The clans from the first, now and seven days ago.
    order: Vec<String>,
    former_order: Vec<String>,
}

#[derive(Default)]
struct Week {
    points: i64,
    by_member: HashMap<String, i64>,
    by_source: HashMap<String, i64>,
}

impl Weeks {
    async fn read(db: &ADb, data_id: &str, season: i32) -> Result<Self, DbErr> {
        let since = now() - TimeDelta::days(7);
        let gains = search!(event::Entity =>
            GuildId eq data_id, Season eq season, CreatedAt gte since)
        .into_select()
        .select_only()
        .columns([
            event::Column::ClanId,
            event::Column::UserId,
            event::Column::Source,
        ])
        .column_as(event::Column::Amount.sum(), "points")
        .group_by(event::Column::ClanId)
        .group_by(event::Column::UserId)
        .group_by(event::Column::Source)
        .into_tuple::<(String, String, String, Option<i64>)>()
        .all(db);
        let (gains, totals) = tokio::try_join!(gains, points_of_clans(db, data_id, season))?;
        let mut weeks = Self {
            totals,
            ..Self::default()
        };
        for (clan_id, user_id, source, points) in gains {
            let points = points.unwrap_or(0);
            let week = weeks.of_clans.entry(clan_id).or_default();
            week.points += points;
            *week.by_source.entry(source).or_default() += points;
            // Given to the clan as a whole, by nobody.
            if user_id != WHOLE_CLAN {
                *week.by_member.entry(user_id).or_default() += points;
            }
        }
        Ok(weeks)
    }

    fn rank(&mut self, clans: &[clan::Model]) {
        let total = |id: &str| self.totals.get(id).copied().unwrap_or(0);
        let gained = |id: &str| self.of_clans.get(id).map_or(0, |week| week.points);
        let ranked = |score: &dyn Fn(&str) -> i64| {
            let mut order: Vec<String> = clans.iter().map(|clan| clan.id.clone()).collect();
            order.sort_by_key(|id| Reverse(score(id)));
            order
        };
        let order = ranked(&|id| total(id));
        let former_order = ranked(&|id| total(id) - gained(id));
        self.order = order;
        self.former_order = former_order;
    }

    fn embed_of(&self, clan: &clan::Model, week: &str, count: usize, lang: Lang) -> Option<Embed> {
        let told = self.of_clans.get(&clan.id)?;
        let sources = from_the_most(&told.by_source, |points| points != 0);
        if sources.is_empty() {
            return None;
        }
        let number = |points: i64| grouped_number(points, lang.code());
        let text = |name: &str| said(lang, &format!("x3_clandigest_{name}"));
        let with = |name: &str, values: &[(&str, &str)]| {
            said_with(lang, &format!("x3_clandigest_{name}"), values)
        };

        let place = |order: &[String]| {
            let place = order.iter().position(|id| *id == clan.id);
            place.map_or(count, |place| place + 1)
        };
        let (rank, former) = (place(&self.order), place(&self.former_order));
        let moved = match rank.cmp(&former) {
            std::cmp::Ordering::Less => format!(" (▲ {})", former - rank),
            std::cmp::Ordering::Equal => String::new(),
            std::cmp::Ordering::Greater => format!(" (▼ {})", rank - former),
        };
        let rank = ordinal(rank, lang);
        let total = count.to_string();
        let standing = [("rank", rank.as_str()), ("total", &total), ("move", &moved)];
        let mut fields = vec![(text("rank_name"), with("rank_value", &standing), true)];

        let mut carried = from_the_most(&told.by_member, |points| points > 0);
        carried.truncate(MOST_CONTRIBUTORS);
        if !carried.is_empty() {
            let lines = carried
                .iter()
                .enumerate()
                .map(|(place, (user_id, points))| {
                    format!("**{}.** <@{user_id}> · {}", place + 1, number(*points))
                });
            let lines: Vec<String> = lines.collect();
            fields.push((text("carried_name"), lines.join("\n"), false));
        }
        let lines = sources.iter().map(|(source, points)| {
            let source = match *source {
                "XP" => text("src_xp"),
                "ADMIN" => text("src_admin"),
                "DROP" => text("src_drop"),
                "RPG" => text("src_rpg"),
                other => other.to_owned(),
            };
            format!("{source} · {}", number(*points))
        });
        let lines: Vec<String> = lines.collect();
        fields.push((text("sources_name"), lines.join("\n"), false));

        let points = number(told.points);
        let summary = [("week", week), ("points", points.as_str())];
        Some(Embed {
            color: COLOUR,
            title: with("title", &[("clan", &clan.name)]),
            description: Some(with("description", &summary)),
            fields,
            timestamp: iso_date(&now()),
            ..Embed::default()
        })
    }
}

/// The amounts that `count`, from the largest.
fn from_the_most(amounts: &HashMap<String, i64>, count: fn(i64) -> bool) -> Vec<(&str, i64)> {
    let amounts = amounts.iter().filter(|(_, points)| count(**points));
    let mut amounts: Vec<(&str, i64)> = amounts
        .map(|(name, points)| (name.as_str(), *points))
        .collect();
    amounts.sort_by_key(|(name, points)| (Reverse(*points), *name));
    amounts
}

fn ordinal(rank: usize, lang: Lang) -> String {
    let ending = if lang.code() == "fr" {
        if rank == 1 { "er" } else { "e" }
    } else {
        match (rank % 100, rank % 10) {
            (11..=13, _) => "th",
            (_, 1) => "st",
            (_, 2) => "nd",
            (_, 3) => "rd",
            _ => "th",
        }
    };
    format!("{rank}{ending}")
}
