//! The seasons of the clans: ended now (`POST /clans/reset-season`), called back
//! (`POST /clans/rollback-season`), or all of it started again (`POST
//! /clans/reset-all`). One whose date comes ends by itself.
mod announcements;
mod bettors;
mod ending;
mod full_reset;
mod leaders;
mod rollback;

pub use full_reset::reset_all;
pub use rollback::roll_back;
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::DerivePartialModel,
};

use super::{CLANS, enter, record_write};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::{db::now, server_part::ServerPart};
use base_redis::{
    asked_of_bot::{Unanswered, ask},
    shared_with_bot::forget_server_at_once,
};
use base_scheduling::background::run_in_background;
use base_web::response::Failure;
use entities_games::rpg_raid as raid;
use entities_servers::guild;
use guild_core::{
    access::Own,
    features::of_server_named,
    network::{data_server, data_server_of},
};
use guild_progression::clans::SETTLE_RAID;

/// The module that has the raids.
const ECONOMY: &str = "economy";

/// Every team is paid, one after the other.
const LONGEST_SETTLING: Duration = Duration::from_secs(45);

/// Where the seasons of a server are.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub(crate) struct SeasonState {
    pub current_clan_season: i32,
    pub clan_season_starts_at: Option<NaiveDateTime>,
    pub clan_season_ends_at: Option<NaiveDateTime>,
    pub last_winning_clan_id: Option<String>,
}

impl SeasonState {
    /// When the next season runs: as long as this one, from `now`. A season without
    /// a length would be over at once, and end again and again.
    fn next_dates(&self, now: NaiveDateTime) -> Option<(NaiveDateTime, NaiveDateTime)> {
        let length = self.clan_season_ends_at? - self.clan_season_starts_at?;
        (length > runique::chrono::Duration::zero()).then(|| (now, now + length))
    }
}

fn unknown_server() -> Failure {
    Failure::unknown("api.server_not_found")
}

fn season_answer(season: i32) -> Response {
    Json(json!({ "currentClanSeason": season })).into_response()
}

/// Whether the clans fight a raid.
async fn fight_a_raid(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let data_id = data_server_of(db, guild_id, raid::Entity).await;
    let open = search!(raid::Entity =>
        GuildId eq data_id, Status eq "OPEN", TeamMode ne "RPG_GUILD");
    Ok(open.count(db).await? > 0)
}

/// Has the raid of the clans settled before the season ends, for its points to count in it.
async fn settle_raid(engine: &AEngine, guild_id: &str) -> Result<(), Failure> {
    if !fight_a_raid(&engine.db, guild_id).await? {
        return Ok(());
    }
    let asked = ask(
        engine,
        ECONOMY,
        SETTLE_RAID,
        guild_id,
        Value::Null,
        LONGEST_SETTLING,
    );
    let why = match asked.await {
        Ok(_) => return Ok(()),
        Err(why) => why,
    };
    tracing::error!(?why, guild_id, "raid non soldé avant la fin de la saison");
    let status = match why {
        // A raid that can't be settled doesn't hold the season back, as in the bot.
        Unanswered::Failed(_) => return Ok(()),
        Unanswered::TooSlow => StatusCode::GATEWAY_TIMEOUT,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    };
    Err(Failure::because(status, "api.bot_unreachable"))
}

/// `POST /clans/reset-season`: ends the season under way, whose winners are
/// rewarded once the answer is sent.
pub async fn reset_season(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let (engine, member) = (&engine, &member);
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter(db, member, |rights| rights.can_configure).await?;
    let Some(ending) = change_season(engine, guild_id, data_id).await? else {
        let state = SeasonState::of_server(db, guild_id).await?;
        let state = state.ok_or_else(unknown_server)?;
        return Ok(season_answer(state.current_clan_season));
    };
    let next = ending.next;
    run_in_background("fin de la saison des clans", Box::pin(ending.run()));

    let details = format!("Saison de clan réinitialisée. Nouvelle saison active: {next}");
    record_write(engine, member, "Reset Saison de Clans", &details).await;
    Ok(season_answer(next))
}

/// Opens the season that follows. What the end of the last one brings is left to do;
/// `None` when someone else just ended it: rewarded twice, it would pay twice.
async fn change_season(
    engine: &AEngine,
    guild_id: &str,
    data_id: String,
) -> Result<Option<ending::Ending>, Failure> {
    let db = &engine.db;
    settle_raid(engine, guild_id).await?;
    let state = SeasonState::of_server(db, guild_id).await?;
    let state = state.ok_or_else(unknown_server)?;
    let (ended, next) = (state.current_clan_season, state.current_clan_season + 1);
    let now = now();
    let dates = state.next_dates(now);
    let changed = guild::Entity::update_many()
        .set(guild::ActiveModel {
            current_clan_season: Set(next),
            clan_season_starts_at: Set(dates.map(|(starts_at, _)| starts_at)),
            clan_season_ends_at: Set(dates.map(|(_, ends_at)| ends_at)),
            updated_at: Set(now),
            ..Default::default()
        })
        .filter(guild::Column::Id.eq(guild_id))
        .filter(guild::Column::CurrentClanSeason.eq(ended))
        .exec(db)
        .await?;
    Ok((changed.rows_affected > 0).then(|| ending::Ending {
        engine: engine.clone(),
        guild_id: guild_id.to_string(),
        data_id,
        ended,
        next,
    }))
}

/// Ends the seasons whose date is past, on the servers `is_served` keeps. One that can't
/// be ended now is at the next pass.
pub async fn end_those_due(engine: &AEngine, is_served: fn(&str) -> bool) -> Result<(), DbErr> {
    let db = &engine.db;
    let due: Vec<String> =
        search!(guild::Entity => ClansEnabled eq true, ClanSeasonEndsAt lte now())
            .into_select()
            .select_only()
            .column(guild::Column::Id)
            .into_tuple()
            .all(db)
            .await?;
    for guild_id in due.iter().filter(|guild_id| is_served(guild_id)) {
        if let Err(error) = end_due(engine, guild_id).await {
            tracing::error!(?error, guild_id, "saison de clans non terminée");
        }
    }
    Ok(())
}

async fn end_due(engine: &AEngine, guild_id: &str) -> Result<(), Failure> {
    let modules = of_server_named(&engine.db, guild_id).await?;
    if !modules.is_some_and(|(_, _, states)| states.get(CLANS) == Some(&true)) {
        return Ok(());
    }
    let data_id = data_server(&engine.db, guild_id).await;
    if let Some(ending) = change_season(engine, guild_id, data_id).await? {
        Box::pin(ending.run()).await?;
    }
    forget_server_at_once(engine, guild_id).await;
    tell_pages(guild_id, live_updates::CLANS);
    Ok(())
}
