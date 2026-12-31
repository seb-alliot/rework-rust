//! The seasons of the clans: ended now (`POST /clans/reset-season`), called back
//! (`POST /clans/rollback-season`), or all of it started again (`POST
//! /clans/reset-all`).
mod announcements;
mod bettors;
mod ending;
mod full_reset;
mod leaders;
mod rollback;

pub use full_reset::reset_all;
pub use rollback::roll_back;
use runique::sea_orm::DerivePartialModel;
use runique::{
    aliases::ADb,
    axum::{body::Body, http},
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{enter, record_write};
use base_bot::relay::forward_to_bot;
use base_database::db::now;
use base_redis::asked_of_bot::{Unanswered, ask};
use base_scheduling::background::run_in_background;
use base_web::response::Failure;
use entities_games::rpg_raid as raid;
use entities_servers::guild;
use guild_core::{
    access::{InGuild, Own},
    network::data_server_of,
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
    /// `None` for a server the database doesn't know.
    pub async fn read(db: &ADb, guild_id: &str) -> Result<Option<Self>, DbErr> {
        guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(db)
            .await
    }

    /// When the next season runs: as long as this one, from `now`. A season without
    /// a length would be over at once, and end again and again.
    fn next_dates(&self, now: NaiveDateTime) -> Option<(NaiveDateTime, NaiveDateTime)> {
        let length = self.clan_season_ends_at? - self.clan_season_starts_at?;
        (length > runique::chrono::Duration::zero()).then(|| (now, now + length))
    }
}

fn unknown_server() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.server_not_found"))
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
/// `false` while the TypeScript bot has the raids: it settles them as it ends the season.
async fn settle_raid(engine: &AEngine, guild_id: &str) -> Result<bool, Failure> {
    if !fight_a_raid(&engine.db, guild_id).await? {
        return Ok(true);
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
        Ok(_) => return Ok(true),
        Err(Unanswered::NotTakenOver) => return Ok(false),
        Err(why) => why,
    };
    tracing::error!(?why, guild_id, "raid non soldé avant la fin de la saison");
    let status = match why {
        // A raid that can't be settled doesn't hold the season back, as in the bot.
        Unanswered::Failed(_) => return Ok(true),
        Unanswered::TooSlow => StatusCode::GATEWAY_TIMEOUT,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    };
    Err(Failure::refused(status, &t("api.bot_unreachable")))
}

/// `POST /clans/reset-season`: ends the season under way, whose winners are
/// rewarded once the answer is sent. `None` when the TypeScript bot has to end it,
/// with its raid.
pub async fn end_season(engine: &AEngine, member: &InGuild) -> Result<Option<Response>, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter(db, member, |rights| rights.can_configure).await?;
    if !settle_raid(engine, guild_id).await? {
        return Ok(None);
    }
    let state = SeasonState::read(db, guild_id).await?;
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
    if changed.rows_affected == 0 {
        // Someone else just ended it: rewarded twice, it would pay twice.
        let state = SeasonState::read(db, guild_id).await?;
        let state = state.ok_or_else(unknown_server)?;
        return Ok(Some(season_answer(state.current_clan_season)));
    }

    let ending = ending::Ending {
        engine: engine.clone(),
        guild_id: guild_id.to_string(),
        data_id,
        ended,
        next,
    };
    run_in_background("fin de la saison des clans", Box::pin(ending.run()));

    let details = format!("Saison de clan réinitialisée. Nouvelle saison active: {next}");
    record_write(engine, member, "Reset Saison de Clans", &details).await;
    Ok(Some(season_answer(next)))
}

/// [`end_season`] for its address.
pub async fn reset_season(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    match end_season(&engine, &member).await? {
        Some(answer) => Ok(answer),
        None => Ok(forward_to_bot(request).await),
    }
}
