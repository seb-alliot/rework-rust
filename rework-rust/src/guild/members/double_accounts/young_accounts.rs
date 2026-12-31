//! `POST /detections/scan`: suspects the members whose account was created shortly before
//! they joined.
// Bot: dcDetectionService.ts, `scanGuildMembersForYoungAccounts`.
use runique::{
    chrono::TimeDelta,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::Lang,
};
use sea_query::OnConflict;

use super::{Doing, enter};
use base_database::db::now;
use base_discord::{
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
    },
    server_content::server::{self, Member},
};
use base_discord_people::{
    identities::{account_avatar, usual_avatar},
    new_profiles::profile_of,
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{created_at_of_id, iso_date},
    sent_values::date_in,
};
use entities_servers::member_profile::{Column, Entity};
use guild_core::{
    access::{InGuild, Own},
    language,
    network::data_server,
};
use guild_discord_logs::event_channel;
use guild_moderation::{asked_verifications::delivery::managers_of, bot_texts::said};
use member_notifications::{
    kinds::ACCOUNTS_DETECTED,
    sending::{Notice, Severity, Ways, send_to_each},
};

pub const USUAL_DAYS: i64 = 3;
const MOST_DAYS: i64 = 30;
/// The profiles written in one go.
const AT_ONCE: usize = 500;
const PICTURE: u16 = 256;
/// What a young account weighs, out of 100.
const SCORE: &str = "30";
const ORANGE: u32 = 0xff_a5_00;
const PAGE: &str = "/security/accounts/detections";
const EVENT: &str = "alt_detection";

/// How many members were looked at, and the young accounts among them.
#[derive(Default)]
pub struct Scanned {
    pub looked_at: usize,
    pub young: Vec<Young>,
}

pub struct Young {
    pub user_id: String,
    /// How old the account was on its arrival, as [`said_age`] says it.
    pub age: String,
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let scanned = scan(&engine, &member, sent.get("thresholdDays")).await?;
    let answer = json!({
        "success": true,
        "scannedCount": scanned.looked_at,
        "flaggedCount": scanned.young.len(),
    });
    Ok(Json(answer).into_response())
}

/// Suspects those whose account was at most `days` old when they joined, and tells the
/// staff of those not suspected yet.
pub async fn scan(
    engine: &AEngine,
    member: &InGuild,
    days: Option<&Value>,
) -> Result<Scanned, Failure> {
    enter(&engine.db, member, Doing::Writing).await?;
    let days = match days {
        None => USUAL_DAYS,
        Some(days) => {
            threshold(days).ok_or_else(|| Failure::wrong("api.detection_days_invalid"))?
        }
    };
    scan_server(engine, &member.guild_id, days).await
}

/// [`scan`] of the server `guild_id`, for who was already let do it.
pub async fn scan_server(engine: &AEngine, guild_id: &str, days: i64) -> Result<Scanned, Failure> {
    let db = &engine.db;
    let longest = TimeDelta::days(days);
    let data_id = data_server(db, guild_id).await;
    let members = server::all_members(guild_id).await?;
    let suspected: HashSet<String> =
        search!(Entity => GuildId eq data_id.as_str(), IsSuspectedDc eq true)
            .into_select()
            .select_only()
            .column(Column::UserId)
            .into_tuple()
            .all(db)
            .await?
            .into_iter()
            .collect();

    let mut scanned = Scanned::default();
    let mut new: Vec<(&Member, TimeDelta)> = Vec::new();
    for member in members.iter().filter(|member| !member.user.bot) {
        scanned.looked_at += 1;
        let is_young = |age: &TimeDelta| *age >= TimeDelta::zero() && *age <= longest;
        if let Some(age) = age_on_arrival(member).filter(is_young) {
            scanned.young.push(Young {
                user_id: member.id().to_string(),
                age: said_age(age),
            });
            if !suspected.contains(member.id()) {
                new.push((member, age));
            }
        }
    }
    suspect(db, guild_id, &data_id, &new).await?;
    if new.is_empty() {
        return Ok(scanned);
    }
    forget_server_at_once(engine, guild_id).await;
    // Discord takes a few messages at a time: the answer doesn't wait for them all.
    let found = new.into_iter().map(|(member, age)| Found::of(member, age));
    let found: Vec<Found> = found.collect();
    let (db, guild_id) = (db.clone(), guild_id.to_string());
    tokio::spawn(async move { tell_staff(&db, &guild_id, found).await });
    Ok(scanned)
}

/// A whole number of days, also when it is written as text.
fn threshold(sent: &Value) -> Option<i64> {
    let written = || sent.as_str().and_then(|sent| sent.trim().parse().ok());
    let days = sent.as_i64().or_else(written)?;
    (1..=MOST_DAYS).contains(&days).then_some(days)
}

fn age_on_arrival(member: &Member) -> Option<TimeDelta> {
    let joined = member.joined_at.as_deref().and_then(date_in)?;
    Some(joined - created_at_of_id(member.id())?)
}

async fn suspect(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    new: &[(&Member, TimeDelta)],
) -> Result<(), DbErr> {
    for some in new.chunks(AT_ONCE) {
        let profiles = some.iter().map(|(member, _)| {
            let mut profile = profile_of(guild_id, member);
            profile.id = Set(Uuid::now_v7().to_string());
            profile.guild_id = Set(data_id.to_string());
            profile.user_id = Set(member.id().to_string());
            profile.is_suspected_dc = Set(true);
            profile.updated_at = Set(now());
            profile
        });
        Entity::insert_many(profiles)
            .on_conflict(
                OnConflict::columns([Column::GuildId, Column::UserId])
                    .update_columns([Column::IsSuspectedDc, Column::UpdatedAt])
                    .to_owned(),
            )
            .exec_without_returning(db)
            .await?;
    }
    Ok(())
}

/// A member just suspected, as the staff is told of them.
struct Found {
    user_id: String,
    tag: String,
    picture: String,
    created_at: Option<i64>,
    age: String,
}

impl Found {
    fn of(member: &Member, age: TimeDelta) -> Self {
        let user_id = member.id();
        Self {
            user_id: user_id.to_string(),
            tag: member.user.tag(),
            picture: account_avatar(&member.user, PICTURE).unwrap_or_else(|| usual_avatar(user_id)),
            created_at: created_at_of_id(user_id).map(|date| date.and_utc().timestamp()),
            age: said_age(age),
        }
    }
}

async fn tell_staff(db: &ADb, guild_id: &str, found: Vec<Found>) {
    let lang = language::chosen(db, guild_id).await;
    let managers = managers_of(db, guild_id).await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "staff non lu, doubles comptes non signalés");
        Vec::new()
    });
    let title = said(lang, "x7_dcdetect_notif_title", &[]);
    for found in found {
        event_channel::publish(db, guild_id, EVENT, None, alert(&found, lang)).await;
        let message = said(lang, "x7_dcdetect_notif_message", &[("tag", &found.tag)]);
        let notice = Notice {
            guild_id,
            user_id: "",
            kind: &ACCOUNTS_DETECTED,
            title: &title,
            message: &message,
            severity: Severity::Warning,
            link: Some(PAGE),
            actor_id: None,
            data: None,
        };
        let managers = managers.iter().map(String::as_str);
        send_to_each(db, managers, &notice, || Ways {
            group_key: Some("security.alt_detected"),
            without_dm: true,
            ..Ways::default()
        })
        .await;
    }
}

/// The alert, with the buttons the bot answers.
fn alert(found: &Found, lang: Lang) -> Message {
    let user_id = found.user_id.as_str();
    let text = |key: &str| said(lang, &format!("x7_dcdetect_{key}"), &[]);
    let about = [("tag", found.tag.as_str()), ("id", user_id)];
    let signals = [("count", "1"), ("plural", "")];
    let created = found.created_at.map(|date| format!("<t:{date}:R>"));
    let why = format!(
        "`{SCORE}pts` Compte créé {} avant l'arrivée sur le serveur.",
        found.age
    );
    let embed = Embed {
        title: text("embed_title"),
        color: ORANGE,
        thumbnail: Some(found.picture.clone()),
        description: Some(said(lang, "x7_dcdetect_embed_description", &about)),
        fields: vec![
            (
                text("field_score"),
                format!("**{SCORE}/100** ({})", text("sev_medium")),
                true,
            ),
            (
                text("field_heuristics"),
                said(lang, "x7_dcdetect_signal_count", &signals),
                true,
            ),
            (text("field_reliability"), text("one_family"), true),
            (text("field_created"), created.unwrap_or_default(), true),
            (text("field_reasons"), why, false),
            (text("field_alts"), text("none_m"), false),
        ],
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    let link = Button::new(
        Style::Success,
        format!("dc_validate_{user_id}_none"),
        text("button_link"),
    );
    let dismiss = Button::new(
        Style::Secondary,
        format!("dc_reject_{user_id}"),
        text("button_false_positive"),
    );
    Message::embed(embed).with_components(vec![Component::buttons(vec![link, dismiss])])
}

/// The days, hours and minutes of `age`, in French; its seconds when it has none of them.
pub fn said_age(age: TimeDelta) -> String {
    let seconds = age.num_seconds().max(1);
    let parts = [
        (seconds / 86_400, "jour"),
        (seconds % 86_400 / 3600, "heure"),
        (seconds % 3600 / 60, "minute"),
    ];
    let named = |(count, name): (i64, &str)| {
        let plural = if count > 1 { "s" } else { "" };
        format!("{count} {name}{plural}")
    };
    let parts: Vec<String> = parts
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(named)
        .collect();
    if parts.is_empty() {
        named((seconds, "seconde"))
    } else {
        parts.join(" ")
    }
}
