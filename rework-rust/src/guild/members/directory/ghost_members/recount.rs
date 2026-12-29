//! Counting the active members again.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::{
    Counts, Doing, JOURNAL, STATUSES, enter, present,
    settings::{Settings, save},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_web::response::Failure;
use entities_measures::ghost_analyzer_config as settings;
use entities_servers::member_profile as profile;
use guild_core::{access::Own, journal, network::data_server};

/// Profiles updated by one query: a larger list of identifiers slows it down.
const MOST_UPDATED_AT_ONCE: usize = 1_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Status {
    Active,
    Spectator,
    Inactive,
    New,
}

impl Status {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Spectator => "SPECTATOR",
            Self::Inactive => "INACTIVE",
            Self::New => "NEW",
        }
    }
}

/// What tells when a member last showed up.
pub(super) type Activity = (
    String,
    Option<NaiveDateTime>,
    NaiveDateTime,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
);

pub(super) fn activity_of(member: &profile::Model) -> Activity {
    (
        member.user_id.clone(),
        member.guild_joined_at,
        member.first_seen_at,
        member.last_message_at,
        member.voice_last_joined_at,
        member.voice_last_left_at,
        member.last_reaction_at,
        member.last_dashboard_login_at,
    )
}

/// `POST /ghost-members/recompute`: gives every member of the server their
/// status again.
pub async fn recompute(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let settings = Settings::of(db, &data_id).await?;
    let at = now();
    let members: Vec<Activity> = present(&data_id)
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::GuildJoinedAt,
            profile::Column::FirstSeenAt,
            profile::Column::LastMessageAt,
            profile::Column::VoiceLastJoinedAt,
            profile::Column::VoiceLastLeftAt,
            profile::Column::LastReactionAt,
            profile::Column::LastDashboardLoginAt,
        ])
        .into_tuple()
        .all(db)
        .await?;

    let mut by_status: [Vec<&str>; 4] = Default::default();
    for activity in &members {
        let status = status_of(activity, &settings, at);
        let place = STATUSES.iter().position(|known| *known == status);
        by_status[place.unwrap_or_default()].push(&activity.0);
    }
    let transaction = db.begin().await?;
    for (status, having) in STATUSES.iter().zip(&by_status) {
        for some in having.chunks(MOST_UPDATED_AT_ONCE) {
            profile::Entity::update_many()
                .col_expr(profile::Column::GhostStatus, Expr::value(status.name()))
                .col_expr(profile::Column::GhostComputedAt, Expr::value(at))
                .col_expr(profile::Column::UpdatedAt, Expr::value(at))
                .filter(profile::Column::GuildId.eq(data_id.as_str()))
                .filter(profile::Column::UserId.is_in(some.iter().copied()))
                .exec(&transaction)
                .await?;
        }
    }
    let computed = settings::ActiveModel {
        last_computed_at: Set(Some(at)),
        ..Default::default()
    };
    save(&transaction, &data_id, computed).await?;
    transaction.commit().await?;

    let [active, spectators, inactive, new] = by_status.map(|having| having.len() as i64);
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Recalcul Ghost Members",
        details: &format!(
            "Actifs: {active}, spectateurs: {spectators}, inactifs: {inactive}, récents: {new}."
        ),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    let counts = Counts::from([active, spectators, inactive, new]);
    Ok(Json(Recounted { counts }).into_response())
}

#[derive(Serialize)]
struct Recounted {
    counts: Counts,
}

/// The days, and parts of a day, from `since` to `at`.
pub(super) fn days_between(since: NaiveDateTime, at: NaiveDateTime) -> f64 {
    (at - since).num_milliseconds() as f64 / TimeDelta::days(1).num_milliseconds() as f64
}

/// In this order: arrived within the days of grace, wrote lately, was lately in
/// a voice channel, reacted or opened the dashboard, and else shows no sign.
pub(super) fn status_of(activity: &Activity, settings: &Settings, at: NaiveDateTime) -> Status {
    let (_, joined_at, first_seen_at, last_message_at, voice_joined, voice_left, reacted, logged) =
        activity;
    let arrived_at = joined_at.unwrap_or(*first_seen_at);
    if days_between(arrived_at, at) < f64::from(settings.grace_period_days) {
        return Status::New;
    }
    let wrote_lately = last_message_at
        .is_some_and(|wrote| days_between(wrote, at) <= f64::from(settings.inactive_days));
    if wrote_lately {
        return Status::Active;
    }
    let last_silent_sign = [voice_joined, voice_left, reacted, logged]
        .into_iter()
        .flatten()
        .max();
    let showed_up_lately = last_silent_sign
        .is_some_and(|sign| days_between(*sign, at) <= f64::from(settings.spectator_window_days));
    if showed_up_lately {
        Status::Spectator
    } else {
        Status::Inactive
    }
}
