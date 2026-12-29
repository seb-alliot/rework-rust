//! Asking for a proof silences the member and writes to them: how often a moderator, a
//! server and the whole bot may.
// Bot: verificationSpamGuard.ts.
use std::{
    collections::BTreeSet,
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::chrono::TimeDelta;
use runique::{
    prelude::{serde_json::json, *},
    translation::Lang,
    utils::aliases::ADb,
};

use super::{Recent, recent};
use crate::{applied_sanctions::Person, bot_texts::said};
use base_database::db::now;
use base_discord::requests::messages::{Embed, Message, tell};
use base_settings::SETTINGS;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_kotbo_admin::global_admin;
use entities_protection::security_verification::{Column, Entity};

/// What a moderator may ask for in [`WATCHED`].
const MOST_BY_MODERATOR: usize = 5;
const WATCHED: Duration = Duration::from_secs(10 * 60);
/// What all the servers may ask for in an hour, without the appeals.
const MOST_IN_AN_HOUR: u64 = 5;
const HOUR: Duration = Duration::from_secs(3600);
const RED: u32 = 0xed_42_45;

/// When each moderator asked lately. In memory, as the bot's own.
static ASKED: LazyLock<Mutex<HashMap<String, Vec<Instant>>>> = LazyLock::new(Mutex::default);
/// The last time the administrators of the bot were told of the limit of the hour.
static LAST_TOLD: Mutex<Option<Instant>> = Mutex::new(None);

/// The server asking, and for whom.
#[derive(Clone, Copy)]
pub struct Asking<'a> {
    pub guild_id: &'a str,
    pub server_name: &'a str,
    pub moderator: &'a Person,
    pub user_id: &'a str,
    pub lang: Lang,
}

/// Refuses one more request when there were too many.
pub async fn check(db: &ADb, asking: Asking<'_>) -> Result<(), Failure> {
    let Asking {
        guild_id,
        moderator,
        lang,
        ..
    } = asking;
    let place = format!("{} ({guild_id})", asking.server_name);
    let spam = || said(lang, "x8_verifguard_spam_message", &[]);

    let count = count_one_more(&format!("{guild_id}:{}", moderator.id));
    if count > MOST_BY_MODERATOR {
        // Once for each burst.
        if count == MOST_BY_MODERATOR + 1 {
            let (id, tag) = (&moderator.id, &moderator.tag);
            let description = format!(
                "<@{id}> ({tag}) a dépassé {MOST_BY_MODERATOR} demandes en {} min.\nLes demandes \
                 suivantes sont refusées jusqu'à la fin de la fenêtre.",
                WATCHED.as_secs() / 60
            );
            let fields = vec![
                ("Serveur".to_string(), place, false),
                ("Modérateur".to_string(), id.clone(), false),
            ];
            tell_administrators(
                db,
                "🚨 Spam de demandes de vérification",
                description,
                fields,
            )
            .await;
        }
        return Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &spam()));
    }

    let before = recent(db, guild_id, asking.user_id).await?;
    if before.has_pending {
        let why = said(lang, "x8_verifguard_pending", &[]);
        return Err(refused(StatusCode::CONFLICT, &why, before));
    }
    if let Some(until) = before.cooldown_until {
        let wait = waiting(until - now(), lang);
        let why = said(lang, "x8_verifguard_weekly", &[("wait", &wait)]);
        return Err(refused(StatusCode::TOO_MANY_REQUESTS, &why, before));
    }

    let since = now() - TimeDelta::hours(1);
    let asked = search!(Entity => CreatedAt gte since)
        .filter(Column::AppealId.is_null())
        .count(db)
        .await?;
    if asked < MOST_IN_AN_HOUR {
        return Ok(());
    }
    if is_time_to_tell() {
        let description = format!(
            "{asked} vérifications ont été créées en moins d'une heure (plafond : \
             {MOST_IN_AN_HOUR}). Les demandes manuelles suivantes sont refusées."
        );
        let last = format!("{} sur {place}", moderator.tag);
        let fields = vec![("Dernière tentative".to_string(), last, false)];
        let title = "🚨 Plafond global de vérifications atteint";
        tell_administrators(db, title, description, fields).await;
    }
    Err(refused(StatusCode::TOO_MANY_REQUESTS, &spam(), before))
}

fn refused(status: StatusCode, why: &str, before: Recent) -> Failure {
    let said = json!({
        "error": why,
        "verifications": {
            "hasPending": before.has_pending,
            "cooldownUntil": before.cooldown_until.as_ref().map(iso_date),
        },
    });
    Failure::Refused(status, said)
}

/// The requests of the moderator in [`WATCHED`], this one among them.
fn count_one_more(who: &str) -> usize {
    let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    asked.retain(|_, times| {
        times.retain(|time| time.elapsed() < WATCHED);
        !times.is_empty()
    });
    let times = asked.entry(who.to_string()).or_default();
    times.push(Instant::now());
    times.len()
}

fn is_time_to_tell() -> bool {
    let mut last = LAST_TOLD.lock().unwrap_or_else(PoisonError::into_inner);
    if last.is_some_and(|last| last.elapsed() <= HOUR) {
        return false;
    }
    *last = Some(Instant::now());
    true
}

/// What is left to wait, rounded up.
fn waiting(left: TimeDelta, lang: Lang) -> String {
    let up = |part: i64, whole: i64| (part + whole - 1) / whole;
    let minutes = up(left.num_seconds(), 60).max(1);
    let hours = up(minutes, 60);
    let (key, count) = match (minutes, hours) {
        (..60, _) => ("x8_verifguard_wait_minutes", minutes),
        (_, ..48) => ("x8_verifguard_wait_hours", hours),
        _ => ("x8_verifguard_wait_days", up(hours, 24)),
    };
    said(lang, key, &[("count", &count.to_string())])
}

/// Writes to the owner of the bot and to its administrators.
// Bot: acquisitionAlertsService.ts, `notifyBotAdmins`.
async fn tell_administrators(
    db: &ADb,
    title: &str,
    description: String,
    fields: Vec<(String, String, bool)>,
) {
    let known: Result<Vec<String>, DbErr> = global_admin::Entity::find()
        .select_only()
        .column(global_admin::Column::UserId)
        .into_tuple()
        .all(db)
        .await;
    let known = known.unwrap_or_else(|error| {
        tracing::warn!(%error, "administrateurs du bot non lus");
        Vec::new()
    });
    let all: BTreeSet<String> = known
        .into_iter()
        .chain(SETTINGS.discord_owner_id.clone())
        .collect();
    let embed = Embed {
        title: title.to_string(),
        color: RED,
        description: Some(description),
        fields,
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    for user_id in all {
        if let Err(refusal) = tell(&user_id, Message::embed(embed.clone()), "Kotbo").await {
            tracing::warn!(%refusal, user_id, "administrateur du bot non prévenu");
        }
    }
}
