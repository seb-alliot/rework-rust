//! Kicking the members who give no sign, in two steps: who it would be, then those
//! confirmed among them.
// Bot: ghostMembersService.ts, `previewGhostPrune`, `executeGhostPrune`.
use runique::{
    prelude::{serde_json::Value, *},
    translation::{current_lang, t, tf, with_lang},
};

use super::{
    Doing, enter,
    kicking::{Cleanup, Pruned},
    listed::{Row, Safeguards, quietest_first, rows},
    present,
    recount::Status,
    settings::{Settings, ShownSettings},
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use entities_servers::member_profile as profile;
use guild_core::{
    access::{InGuild, Own},
    network::data_server,
};

/// The profiles looked at for one preview.
const MOST_ANALYZED: usize = 1_000;
/// What Discord keeps of a reason, with some room.
const LONGEST_REASON: usize = 400;
/// Those that may be kicked.
const PRUNABLE: [Status; 2] = [Status::Inactive, Status::Spectator];

/// Who a cleanup would kick.
pub struct Preview {
    pub candidates: Vec<Row>,
    /// Those with the right status, but kept.
    pub protected_count: usize,
    pub analyzed_count: usize,
    /// More members have the status than were looked at.
    pub truncated: bool,
    settings: Settings,
}

pub(super) fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// The statuses aimed at: the inactive members when none is right.
fn statuses_in(sent: &Value) -> Vec<Status> {
    let named = sent["statuses"].as_array().map(Vec::as_slice);
    let named = named.unwrap_or_default().iter().filter_map(Value::as_str);
    let statuses: Vec<Status> = named
        .filter_map(|name| PRUNABLE.into_iter().find(|status| status.name() == name))
        .collect();
    if statuses.is_empty() {
        vec![Status::Inactive]
    } else {
        statuses
    }
}

/// `POST /ghost-members/prune/preview`: `{ statuses }`.
pub async fn send_preview(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Shown<'a> {
        candidates: &'a [Row],
        protected_count: usize,
        analyzed_count: usize,
        truncated: bool,
        max_prune_batch: i32,
        config: ShownSettings<'a>,
    }

    let found = preview(&engine, &member, &sent).await?;
    Ok(Json(Shown {
        candidates: &found.candidates,
        protected_count: found.protected_count,
        analyzed_count: found.analyzed_count,
        truncated: found.truncated,
        max_prune_batch: found.settings.max_prune_batch,
        config: found.settings.shown(&member.guild_id),
    })
    .into_response())
}

/// Who would be kicked for the statuses `sent`, once all that protects a member is
/// applied. Nothing is written.
pub async fn preview(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<Preview, Failure> {
    enter(&engine.db, member, Doing::Writing).await?;
    previewed(engine, &member.guild_id, &statuses_in(sent)).await
}

async fn previewed(
    engine: &AEngine,
    guild_id: &str,
    statuses: &[Status],
) -> Result<Preview, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let names = statuses.iter().map(|status| status.name());
    let quiet = present(&data_id).filter(profile::Column::GhostStatus.is_in(names));
    let mut profiles = quietest_first(quiet)
        .limit(MOST_ANALYZED as u64 + 1)
        .all(db)
        .await?;
    let truncated = profiles.len() > MOST_ANALYZED;
    profiles.truncate(MOST_ANALYZED);

    let settings = Settings::of(db, &data_id).await?;
    let safeguards = Safeguards::of(db, guild_id, settings).await?;
    let mut candidates = rows(guild_id, &safeguards, profiles).await?;
    let analyzed_count = candidates.len();
    candidates.retain(|row| {
        let is_aimed_at = statuses.iter().any(|status| status.name() == row.status);
        row.still_in_guild && row.protections.is_empty() && is_aimed_at
    });
    let protected_count = analyzed_count - candidates.len();
    let settings = safeguards.into_settings();
    candidates.truncate(usize::try_from(settings.max_prune_batch).unwrap_or_default());
    Ok(Preview {
        candidates,
        protected_count,
        analyzed_count,
        truncated,
        settings,
    })
}

/// `POST /ghost-members/prune`: `{ statuses, userIds, confirmCount, reason? }`.
pub async fn send_prune(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    Ok(Json(prune(&engine, &member, &sent).await?).into_response())
}

/// Kicks the members confirmed, crossed with a preview made again: who came back or is
/// protected since stays, whatever was sent.
pub async fn prune(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<Pruned, Failure> {
    enter(&engine.db, member, Doing::Writing).await?;
    let Some(asked) = sent["userIds"].as_array() else {
        return Err(refused(&t("api.ghost_prune_list_missing")));
    };
    let mut seen = HashSet::new();
    let mut asked: Vec<&str> = asked.iter().filter_map(Value::as_str).collect();
    asked.retain(|user_id| seen.insert(*user_id));
    if asked.is_empty() {
        return Err(refused(&t("api.ghost_prune_nobody")));
    }
    let confirmed = sent["confirmCount"].as_f64().unwrap_or(-1.0);
    if confirmed != asked.len() as f64 {
        let values = [confirmed.to_string(), asked.len().to_string()];
        return Err(refused(&tf("api.ghost_prune_miscounted", &values)));
    }

    let statuses = statuses_in(sent);
    let found = previewed(engine, &member.guild_id, &statuses).await?;
    let mut targets = found.candidates;
    targets.retain(|row| asked.contains(&row.user_id.as_str()));
    if targets.is_empty() {
        return Err(refused(&t("api.ghost_prune_outdated")));
    }
    let written = sent["reason"].as_str().unwrap_or_default().trim();
    let reason = if written.is_empty() {
        found.settings.prune_reason.as_str()
    } else {
        written
    };
    let cleanup = Cleanup {
        engine: engine.clone(),
        asking: member.clone(),
        reason: cut_text(reason, LONGEST_REASON).to_string(),
        targets,
    };
    let run = cleanup.open(&statuses, &found.settings).await?;
    // Leaving the page doesn't stop it halfway.
    let work = tokio::spawn(with_lang(current_lang(), cleanup.run(run)));
    work.await.unwrap_or_else(|error| {
        tracing::error!(%error, "nettoyage des membres silencieux interrompu");
        let why = t("api.ghost_prune_broken");
        Err(Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why))
    })
}
