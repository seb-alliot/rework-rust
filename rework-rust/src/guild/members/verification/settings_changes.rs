//! `PATCH /api/dashboard/guilds/{guild_id}/verification`: saves how a newcomer proves who
//! they are, what warnings weigh and the cleaning of old bans.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
};

use super::security_verification::{DOUBLE_ACCOUNTS, SECURITY_VERIFICATION};
use base_bot::told::after_write::{WORD_STATISTICS, tell_bot};
use base_database::db::{read_column, set_if_present};
use base_redis::{
    asked_of_bot::{Unanswered, ask},
    shared_with_bot::forget_server_at_once,
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use entities_servers::guild;
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
};

const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 2048;
const LONGEST_REASON: usize = 512;
/// The bot only takes note of it, and works afterwards.
const LONGEST_ANSWER: Duration = Duration::from_secs(10);
/// What a warn given by a filter weighs at most.
const HEAVIEST_WARN: i64 = 3;

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let Value::Object(sent) = sent else {
        let why = t("api.payload_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    change(&engine, &member, &sent).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Whether saving `sent` turns the word statistics on.
async fn starts_word_statistics(
    db: &ADb,
    member: &InGuild,
    sent: &Map<String, Value>,
) -> Result<bool, Failure> {
    if sent.get("wordStatsEnabled") != Some(&Value::Bool(true)) {
        return Ok(false);
    }
    let is_on: Option<bool> = read_column::<guild::Entity, _>(
        db,
        guild::Column::WordStatsEnabled,
        (guild::Column::Id, member.guild_id.as_str()),
    )
    .await?;
    Ok(is_on == Some(false))
}

/// Saves the settings `sent`, by the names of `shown`: what isn't there, or isn't one
/// of its values, stays as it is.
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    sent: &Map<String, Value>,
) -> Result<(), Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, member, SECURITY_VERIFICATION)
        .await?
        .rights(DOUBLE_ACCOUNTS);
    if !member.access.can_manage_settings() && !rights.can_configure {
        return Err(sections::admins_only());
    }
    let switch = |name: &str| set_if_present(sent.get(name).and_then(Value::as_bool));
    let place = |name: &str| {
        let id = sent.get(name);
        set_if_present(id.map(|id| id.as_str().map(str::to_string)))
    };
    let word = |name: &str| sent.get(name).and_then(Value::as_str);
    let written = |name: &str, longest: usize| {
        set_if_present(word(name).map(|written| cut_text(written, longest).to_string()))
    };
    let changes = guild::ActiveModel {
        verification_enabled: switch("verificationEnabled"),
        verification_mode: set_if_present(
            word("verificationMode").and_then(|mode| mode.parse().ok()),
        ),
        verification_action: set_if_present(
            word("verificationAction").and_then(|action| action.parse().ok()),
        ),
        verification_level_command: set_if_present(
            word("verificationLevelCommand").and_then(|level| level.parse().ok()),
        ),
        verification_level_join: set_if_present(
            word("verificationLevelJoin").and_then(|level| level.parse().ok()),
        ),
        verification_channel_id: place("verificationChannelId"),
        verification_fallback_channel_id: place("verificationFallbackChannelId"),
        verification_role_id: place("verificationRoleId"),
        verification_log_channel_id: place("verificationLogChannelId"),
        verification_embed_title: written("verificationEmbedTitle", LONGEST_TITLE),
        verification_embed_desc: written("verificationEmbedDesc", LONGEST_DESCRIPTION),
        verification_embed_color: set_if_present(
            word("verificationEmbedColor").map(str::to_string),
        ),
        verification_on_join: switch("verificationOnJoin"),
        verification_save_ip: switch("verificationSaveIp"),
        verification_save_device: switch("verificationSaveDevice"),
        verification_warn_threshold: set_if_present(limit(sent, "verificationWarnThreshold")),
        verification_warn_auto_mode: set_if_present(
            word("verificationWarnAutoMode")
                .filter(|mode| matches!(*mode, "FULL_AUTO" | "NOTIFY_STAFF"))
                .map(str::to_string),
        ),
        verification_warn_reason: written("verificationWarnReason", LONGEST_REASON),
        warn_weighting_enabled: switch("warnWeightingEnabled"),
        warn_decay_days: set_if_present(limit(sent, "warnDecayDays")),
        automod_warn_weight: set_if_present(
            sent.get("automodWarnWeight")
                .and_then(Value::as_i64)
                .map(|weight| weight.clamp(0, HEAVIEST_WARN) as i32),
        ),
        count_archived_in_warn_score: switch("countArchivedInWarnScore"),
        warn_auto_archive_days: set_if_present(limit(sent, "warnAutoArchiveDays")),
        word_stats_enabled: switch("wordStatsEnabled"),
        ban_hygiene_enabled: switch("banHygieneEnabled"),
        ..<guild::ActiveModel as Default>::default()
    };
    let starts_word_statistics = starts_word_statistics(db, member, sent).await?;
    guild_core::save(db, &member.guild_id, changes).await?;
    forget_server_at_once(engine, &member.guild_id).await;
    if starts_word_statistics {
        index_kept_words(engine, &member.guild_id);
    }
    let entry = journal::Entry {
        module: "Vérification de sécurité",
        action: "Sauvegarde configuration Vérification",
        details: "Configuration de la vérification de sécurité mise à jour.",
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
    Ok(())
}

/// The messages already kept join the statistics of words. Nobody waits for it.
fn index_kept_words(engine: &AEngine, guild_id: &str) {
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    tokio::spawn(async move {
        let asked = ask(
            &engine,
            "analytics",
            "word_stats_turned_on",
            &guild_id,
            Value::Null,
            LONGEST_ANSWER,
        );
        match asked.await {
            Ok(_) => {}
            Err(Unanswered::NotTakenOver) => tell_bot(&guild_id, WORD_STATISTICS),
            Err(error) => tracing::warn!(?error, guild_id, "indexation des mots non lancée"),
        }
    });
}

/// A number of days or of warns: 0 and `null` are none. `None` when it isn't one.
fn limit(sent: &Map<String, Value>, name: &str) -> Option<Option<i32>> {
    match sent.get(name)? {
        Value::Null => Some(None),
        number => match number.as_i64()? {
            0 => Some(None),
            number => i32::try_from(number)
                .ok()
                .filter(|number| *number > 0)
                .map(Some),
        },
    }
}
